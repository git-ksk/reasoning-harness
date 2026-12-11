"""Read-only local cloud quota observation. Never authorizes or dispatches evaluations."""
import argparse
import datetime as dt
import json
import subprocess
import time
import urllib.parse
import urllib.request

PROJECT = "gen-lang-client-0780907244"
SERVICE = "generativelanguage.googleapis.com"
REPOSITORY = "git-ksk/reasoning-harness"
ACTIVE_CI_STATUSES = ("queued", "in_progress", "waiting", "requested", "pending")
MODEL = "gemini-3.5-flash-lite"
WINDOW_HOURS = 25
CONSERVATIVE_WINDOW_HOURS = 168
RESERVE = 100
MAX_OBSERVATION_SECONDS = 120
EXPECTED = {"requests_per_day": 500, "requests_per_minute": 15,
            "input_tokens_per_minute": 250000}


class CheckError(ValueError):
    pass


def require(condition, reason):
    if not condition:
        raise CheckError(reason)


def read(*args):
    return subprocess.check_output(args, text=True, stderr=subprocess.DEVNULL,
                                   timeout=30).strip()


def strict_pairs(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate_json_key")
        result[key] = value
    return result


def reject_constant(_):
    raise CheckError("invalid_json_constant")


def decode_management_json(raw):
    return json.loads(raw, object_pairs_hook=strict_pairs,
                      parse_constant=reject_constant)


def nonnegative_int(value):
    require(type(value) in (str, int) and str(value).isascii()
            and str(value).isdigit(), "invalid_counter")
    return int(value)


def effective_limits(metrics):
    names = {
        ("generate_content_free_tier_requests", "1/d/{project}/{model}"): "requests_per_day",
        ("generate_content_free_tier_requests", "1/min/{project}/{model}"): "requests_per_minute",
        ("generate_content_free_tier_input_token_count", "1/min/{project}/{model}"): "input_tokens_per_minute",
    }
    found = {}
    require(isinstance(metrics, list), "quota_response")
    for metric in metrics:
        for limit in metric.get("consumerQuotaLimits", []):
            key = names.get((metric["metric"].removeprefix(SERVICE + "/"), limit["unit"]))
            if key is None or not metric["metric"].startswith(SERVICE + "/"):
                continue
            for bucket in limit.get("quotaBuckets", []):
                if bucket.get("dimensions") == {"model": MODEL}:
                    require(key not in found, "duplicate_quota")
                    found[key] = nonnegative_int(bucket.get("effectiveLimit"))
    require(found == EXPECTED, "quota_changed_or_missing")
    return found


def request_count(fetch):
    total = pages = points = 0
    token = None
    seen = set()
    while True:
        require(pages < 100, "page_limit")
        page = fetch(token)
        require(isinstance(page, dict) and not page.get("executionErrors")
                and not page.get("unreachable"), "incomplete_monitoring")
        rows = page.get("timeSeries", [])
        require(isinstance(rows, list), "monitoring_response")
        pages += 1
        for row in rows:
            require(row["metric"]["type"] == "serviceruntime.googleapis.com/api/request_count"
                    and row["resource"]["labels"]["service"] == SERVICE, "metric_scope")
            for point in row["points"]:
                total += nonnegative_int(point["value"]["int64Value"])
                points += 1
        token = page.get("nextPageToken", "")
        require(isinstance(token, str), "invalid_page_token")
        if not token:
            break
        require(isinstance(token, str) and token not in seen, "pagination_cycle")
        seen.add(token)
    # Empty results do not establish telemetry availability.
    require(points > 0, "no_monitoring_observation")
    return total, pages


def validate_billing(billing):
    require(isinstance(billing, dict) and billing.get("projectId") == PROJECT
            and billing.get("billingEnabled") is False
            and billing.get("billingAccountName") == "", "billing_not_confirmed_disabled")


def validate(billing, quotas, count, planned):
    validate_billing(billing)
    limits = effective_limits(quotas)
    require(type(planned) is int and 1 <= planned <= limits["requests_per_day"]
            and type(count) is int and count >= 0, "invalid_budget")
    require(count + planned + RESERVE <= limits["requests_per_day"], "insufficient_headroom")
    return limits


def assess_observation(report, now):
    """Provider-free data check for design review; never an admission decision.

    A caller can fabricate any report. Even a fresh, consistent report is
    neither authenticated cloud evidence nor execution authority.
    """
    require(isinstance(report, dict) and report.get("status") == "OBSERVED"
            and report.get("project") == PROJECT and report.get("model") == MODEL,
            "observation_scope")
    require(report.get("billing_enabled") is False
            and report.get("billing_account_linked") is False
            and report.get("live_authorized") is False
            and type(report.get("provider_calls")) is int
            and report["provider_calls"] == 0, "observation_state")
    try:
        end = dt.datetime.fromisoformat(report.get("monitoring_end_utc", ""))
    except (TypeError, ValueError) as exc:
        raise CheckError("observation_time") from exc
    require(isinstance(now, dt.datetime) and now.utcoffset() is not None and end.tzinfo is not None
            and end.utcoffset() == dt.timedelta(0), "observation_time")
    age = (now - end).total_seconds()
    # Conservative data-review window; not an execution authorization TTL.
    require(0 <= age <= MAX_OBSERVATION_SECONDS, "observation_stale_or_future")
    require(type(report.get("pages")) is int and 1 <= report["pages"] <= 100
            and type(report.get("monitoring_window_hours")) is int
            and report["monitoring_window_hours"] in (WINDOW_HOURS, CONSERVATIVE_WINDOW_HOURS)
            and type(report.get("reserved_headroom")) is int
            and report["reserved_headroom"] == RESERVE
            and isinstance(report.get("effective_limits"), dict)
            and all(type(v) is int for v in report["effective_limits"].values())
            and report["effective_limits"] == EXPECTED, "observation_bounds")
    used, planned = report.get("observed_all_api_requests"), report.get("planned_requests")
    require(type(used) is int and used >= 0 and type(planned) is int and planned >= 1
            and used + planned + RESERVE <= EXPECTED["requests_per_day"], "invalid_budget")
    return {"status": "DATA_CONSISTENT_ONLY", "age_seconds": age,
            "authenticity_verified": False, "live_authorized": False,
            "provider_calls": 0}


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def inspect(planned, *, window_hours=WINDOW_HOURS):
    # Explicit broader window only: use the FULL nonnegative total as a
    # conservative upper bound on the observed daily count. Never infer
    # zero usage from an empty series, shorten the window, or prorate.
    require(type(window_hours) is int and window_hours in
            (WINDOW_HOURS, CONSERVATIVE_WINDOW_HOURS), "monitoring_window")
    started = time.monotonic()
    billing_command = ("gcloud", "billing", "projects", "describe", PROJECT, "--format=json")
    billing = decode_management_json(read(*billing_command))
    validate_billing(billing)
    quotas = decode_management_json(read("gcloud", "alpha", "services", "quota", "list",
                             "--consumer=projects/" + PROJECT, "--service=" + SERVICE, "--format=json"))
    effective_limits(quotas)
    end = dt.datetime.now(dt.timezone.utc)
    start = end - dt.timedelta(hours=window_hours)
    access_token = read("gcloud", "auth", "print-access-token")
    require(bool(access_token), "missing_management_access")
    opener = urllib.request.build_opener(NoRedirect())
    base = "https://monitoring.googleapis.com/v3/projects/" + PROJECT + "/timeSeries"

    def fetch(page_token):
        params = {"filter": 'metric.type = "serviceruntime.googleapis.com/api/request_count" AND resource.labels.service = "' + SERVICE + '"',
                  "interval.startTime": start.isoformat().replace("+00:00", "Z"),
                  "interval.endTime": end.isoformat().replace("+00:00", "Z"),
                  "view": "FULL", "pageSize": 1000}
        if page_token:
            params["pageToken"] = page_token
        url = base + "?" + urllib.parse.urlencode(params)
        req = urllib.request.Request(url, headers={"Authorization": "Bearer " + access_token})
        with opener.open(req, timeout=20) as response:
            require(response.status == 200 and response.geturl() == url, "monitoring_transport")
            return decode_management_json(response.read())

    count, pages = request_count(fetch)
    billing = decode_management_json(read(*billing_command))
    limits = validate(billing, quotas, count, planned)
    require(time.monotonic() - started <= MAX_OBSERVATION_SECONDS, "observation_too_slow")
    return {"status": "OBSERVED", "project": PROJECT, "model": MODEL,
            "monitoring_end_utc": end.isoformat(), "monitoring_window_hours": window_hours,
            "pages": pages, "observed_all_api_requests": count, "planned_requests": planned,
            "reserved_headroom": RESERVE, "effective_limits": limits, "billing_enabled": False,
            "billing_account_linked": False, "live_authorized": False, "provider_calls": 0,
            "limitations": ["monitoring_delay", "not_a_quota_reservation", "local_observation_only"]
            + (["full_extended_window_count_not_daily_usage"] if window_hours != WINDOW_HOURS else [])}


def observe_ci_activity():
    """Read-only repository-wide activity sample; not a lock or run approval."""
    active = []
    for status in ACTIVE_CI_STATUSES:
        rows = decode_management_json(read(
            "gh", "run", "list", "--repo", REPOSITORY, "--status", status,
            "--limit", "1", "--json", "databaseId,status,workflowName"))
        require(isinstance(rows, list) and len(rows) <= 1, "ci_activity_response")
        for row in rows:
            require(isinstance(row, dict) and row.get("status") == status
                    and type(row.get("databaseId")) is int and row["databaseId"] > 0
                    and isinstance(row.get("workflowName"), str) and bool(row["workflowName"]),
                    "ci_activity_response")
            active.append({"run_id": row["databaseId"], "status": status,
                           "workflow": row["workflowName"]})
    return {"status": "ACTIVITY_OBSERVED" if active else "NO_ACTIVITY_OBSERVED",
            "repository": REPOSITORY, "sampled_statuses": list(ACTIVE_CI_STATUSES),
            "sampled_runs": active, "live_authorized": False, "provider_calls": 0,
            "limitations": ["sequential_non_atomic_sample", "one_run_per_status",
                            "not_a_lock_or_execution_authority"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--planned-requests", type=int)
    mode.add_argument("--ci-status-only", action="store_true",
                      help="read-only CI activity sample; never dispatches a run")
    parser.add_argument("--conservative-week", action="store_true",
                        help="use the entire seven-day observed count; never prorate or authorize live")
    args = parser.parse_args()
    if args.ci_status_only and args.conservative_week:
        parser.error("--conservative-week requires --planned-requests")
    try:
        report = observe_ci_activity() if args.ci_status_only else inspect(
            args.planned_requests, window_hours=CONSERVATIVE_WINDOW_HOURS if args.conservative_week else WINDOW_HOURS)
    except (CheckError, OSError, ValueError, TypeError, KeyError, AttributeError, subprocess.SubprocessError) as exc:
        reason = str(exc) if isinstance(exc, CheckError) else ("ci_activity_unavailable" if args.ci_status_only else "management_observation_unavailable")
        print(json.dumps({"status": "HOLD", "reason": reason, "live_authorized": False, "provider_calls": 0}))
        return 1
    print(json.dumps(report, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
