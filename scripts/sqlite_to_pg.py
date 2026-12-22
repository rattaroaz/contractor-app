#!/usr/bin/env python3
"""Convert SQLite migrations to PostgreSQL SQL for Phase 8."""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SRC = ROOT / "migrations" / "sqlite"
DST = ROOT / "migrations" / "pg"

TEXT_KEEP = {
    "pack_id",
    "api_name",
    "sequence_name",
    "secret_ref",
    "token_hash",
    "email_normalized",
    "password_hash",
    "code_hash",
    "totp_secret",
    "permission_key",
    "entity_api_name",
    "field_api_name",
    "event_kind",
    "subject_table",
    "subject_id",
    "request_id",
    "source_ip",
    "catalog_kind",
    "catalog_sharing",
    "scope_kind",
    "access",
    "client_id",
    "event_id",
    "event_type",
    "subject_ref",
    "sha256",
    "blob_sha256",
    "db_sha256",
    "content_hash",
    "manifest_hash",
    "file_name",
    "owner_table",
    "owner_id",
    "table_name",
    "row_id",
    "column_name",
    "hlc_ts",
    "kind",
    "path",
    "mime",
    "key",
    "value",
    "name",
    "label",
    "platform",
    "role",
}

BOOL_NAMES = {
    "posted",
    "taxable",
    "reversible",
    "archived",
    "succeeded",
    "untrusted_content",
    "tax_on_gross",
    "is_optional",
}

TS_NAMES = {
    "created_at",
    "updated_at",
    "deleted_at",
    "last_seen_at",
    "retired_at",
    "changed_at",
    "approved_at",
    "expires_at",
    "revoked_at",
    "attempted_at",
    "used_at",
    "last_login_at",
    "locked_until",
    "password_changed_at",
    "installed_at",
    "next_attempt_at",
    "last_used_at",
    "price_snapshot_at",
    "issue_date",
    "due_date",
    "billing_period_end",
}

JSON_NAMES = {
    "custom_values",
    "values_json",
    "layout",
    "config",
    "manifest_json",
    "detail_json",
    "metadata_json",
    "redirect_uris_json",
    "events_json",
    "payload_json",
    "scopes_json",
    "capabilities_json",
    "user_modified_json",
    "provenance_json",
    "rates_json",
    "key_columns",
}


def is_uuid_col(name: str) -> bool:
    if name in TEXT_KEEP:
        return False
    if name in {"id", "company_id", "device_id", "actor_id", "user_id"}:
        return True
    if name.endswith("_id"):
        return True
    if name in {"created_by", "updated_by", "approved_by", "replaced_by"}:
        return True
    return False


def is_bool_col(name: str, decl: str) -> bool:
    if name.startswith("is_") or name.startswith("has_"):
        return True
    if name in BOOL_NAMES:
        return True
    if name.endswith("_enabled") or name.endswith("_allowed") or name.endswith("_required"):
        return True
    if re.search(r"CHECK\s*\(\s*" + re.escape(name) + r"\s+IN\s*\(\s*0\s*,\s*1\s*\)", decl, flags=re.I):
        return True
    if name in {
        "access_sensitive",
        "draft",
        "cost_impact",
        "schedule_impact",
        "shift_schedule",
        "backup_withholding",
        "hide_client_pricing",
        "requires_notarization",
        "seventh_day_rule",
        "endorsement_additional_insured_ongoing",
        "endorsement_additional_insured_completed_ops",
        "endorsement_waiver_of_subrogation",
        "endorsement_primary_noncontributory",
    }:
        return True
    return False


def is_ts_col(name: str) -> bool:
    if name in TS_NAMES:
        return True
    if name.endswith("_at") or name.endswith("_until"):
        return True
    return False


def is_json_col(name: str) -> bool:
    if name in JSON_NAMES:
        return True
    if name.endswith("_json"):
        return True
    return False


def convert_default(default: str, pg_type: str) -> str:
    text = default.strip()
    if pg_type == "BOOLEAN":
        if text in {"0", "'0'"}:
            return "FALSE"
        if text in {"1", "'1'"}:
            return "TRUE"
    if pg_type == "JSONB":
        if text.startswith("'") and text.endswith("'"):
            inner = text[1:-1].replace("'", "''")
            return f"'{inner}'::jsonb"
    if pg_type == "TIMESTAMPTZ" and text.startswith("'"):
        return f"{text}::timestamptz"
    return text


def convert_column(line: str) -> str:
    raw = line.rstrip().rstrip(",")
    comma = "," if line.rstrip().endswith(",") else ""
    m = re.match(
        r"^(\s*)([A-Za-z_][A-Za-z0-9_]*)\s+(TEXT|INTEGER|REAL|BLOB)(.*)$",
        raw,
    )
    if not m:
        return line
    indent, name, sqlite_type, rest = m.groups()
    rest_stripped = rest.strip()
    pg_type = sqlite_type
    if sqlite_type == "TEXT":
        if is_uuid_col(name):
            pg_type = "UUID"
        elif is_json_col(name):
            pg_type = "JSONB"
        elif is_ts_col(name):
            pg_type = "TIMESTAMPTZ"
        else:
            pg_type = "TEXT"
    elif sqlite_type == "INTEGER":
        if "PRIMARY KEY AUTOINCREMENT" in rest_stripped.upper() or name == "seq":
            pg_type = "BIGSERIAL"
            rest_stripped = re.sub(
                r"PRIMARY KEY AUTOINCREMENT", "PRIMARY KEY", rest_stripped, flags=re.I
            )
        elif is_bool_col(name, rest_stripped):
            pg_type = "BOOLEAN"
        elif name.endswith("_minor") or name.endswith("_bp") or name in {
            "row_version",
            "next_value",
            "padding",
            "attempts",
            "cursor_seq",
            "failed_login_count",
            "blob_count",
            "size",
            "version",
            "indent_level",
        }:
            pg_type = "BIGINT"
        else:
            pg_type = "BIGINT"
    elif sqlite_type == "REAL":
        pg_type = "DOUBLE PRECISION"
    elif sqlite_type == "BLOB":
        pg_type = "BYTEA"

    def repl_default(match: re.Match[str]) -> str:
        return "DEFAULT " + convert_default(match.group(1), pg_type)

    rest_stripped = re.sub(
        r"DEFAULT\s+((?:'[^']*')|(?:-?\d+(?:\.\d+)?)|(?:NULL))",
        repl_default,
        rest_stripped,
        flags=re.I,
    )
    rest_stripped = rest_stripped.replace("AUTOINCREMENT", "")
    if pg_type == "BOOLEAN":
        rest_stripped = re.sub(
            r"CHECK\s*\(\s*" + re.escape(name) + r"\s+IN\s*\(\s*0\s*,\s*1\s*\)\s*\)",
            "",
            rest_stripped,
            flags=re.I,
        )
    return f"{indent}{name} {pg_type} {rest_stripped}{comma}".replace("  ", " ")


def convert_alter(line: str) -> str:
    m = re.match(
        r"^ALTER TABLE\s+(\w+)\s+ADD COLUMN\s+(\w+)\s+(TEXT|INTEGER|REAL|BLOB)(.*);?\s*$",
        line.strip(),
        flags=re.I,
    )
    if not m:
        return line
    table, name, sqlite_type, rest = m.groups()
    rest = rest.rstrip().rstrip(";")
    fake = convert_column(f"    {name} {sqlite_type}{rest}")
    converted = fake.strip().rstrip(",")
    return f"ALTER TABLE {table} ADD COLUMN {converted};"


def convert_trigger(block: str) -> str:
    header = re.search(
        r"CREATE TRIGGER\s+(\w+)\s+BEFORE\s+(UPDATE|DELETE)(?:\s+OF\s+\w+)?\s+ON\s+(\w+)",
        block,
        flags=re.I,
    )
    if not header:
        return f"-- skipped trigger\n{block}"
    name, event, table = header.groups()
    message = "append-only"
    msg = re.search(r"RAISE\(ABORT,\s*'([^']+)'\)", block)
    if msg:
        message = msg.group(1)
    when = ""
    when_m = re.search(r"\nWHEN\s+(.*?)\nBEGIN", block, flags=re.S | re.I)
    if when_m:
        when = " WHEN (" + when_m.group(1).strip() + ")"
        when = when.replace(" IS NOT ", " IS DISTINCT FROM ")
        when = when.replace("NEW.", "NEW.").replace("OLD.", "OLD.")
    fn = f"{name}_fn"
    return (
        f"CREATE OR REPLACE FUNCTION {fn}() RETURNS trigger AS $$\n"
        f"BEGIN\n"
        f"    RAISE EXCEPTION '{message}';\n"
        f"END;\n"
        f"$$ LANGUAGE plpgsql;\n"
        f"CREATE TRIGGER {name} BEFORE {event.upper()} ON {table}\n"
        f"FOR EACH ROW{when} EXECUTE FUNCTION {fn}();\n"
    )


def convert_sql(sql: str) -> str:
    sql = re.sub(r"^PRAGMA foreign_keys = ON;\s*", "", sql, flags=re.M)
    sql = re.sub(r"\bifnull\s*\(", "COALESCE(", sql, flags=re.I)
    sql = sql.replace("COALESCE(cost_code_id, '')", "COALESCE(cost_code_id::text, '')")
    sql = re.sub(
        r"CREATE VIRTUAL TABLE search_index USING fts5\([\s\S]*?\);",
        "-- FTS5 is replaced by tsvector indexes in 0028_rls_fts.sql\n",
        sql,
    )
    out: list[str] = []
    lines = sql.splitlines()
    i = 0
    while i < len(lines):
        line = lines[i]
        if line.strip().upper().startswith("CREATE TRIGGER"):
            block = [line]
            i += 1
            while i < len(lines):
                block.append(lines[i])
                if lines[i].strip() == "END;":
                    break
                i += 1
            out.append(convert_trigger("\n".join(block)))
            i += 1
            continue
        if line.strip().upper().startswith("ALTER TABLE") and "ADD COLUMN" in line.upper():
            out.append(convert_alter(line))
            i += 1
            continue
        if re.match(r"^\s+[A-Za-z_][A-Za-z0-9_]*\s+(TEXT|INTEGER|REAL|BLOB)\b", line):
            out.append(convert_column(line))
            i += 1
            continue
        converted = line.replace("AUTOINCREMENT", "")
        out.append(converted)
        i += 1
    return "\n".join(out).rstrip() + "\n"


def main() -> None:
    DST.mkdir(parents=True, exist_ok=True)
    files = sorted(SRC.glob("*.sql"))
    for path in files:
        dest = DST / path.name
        dest.write_text(convert_sql(path.read_text(encoding="utf-8")), encoding="utf-8")
        print(f"wrote {dest.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
