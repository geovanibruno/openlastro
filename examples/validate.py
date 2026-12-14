"""Validate local contracts without writing the exported model to disk."""
import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from openapi_spec_validator import validate

spec = json.loads(Path("docs/openapi.json").read_text(encoding="utf-8"))
validate(spec)
schema = json.load(sys.stdin)
Draft202012Validator.check_schema(schema)
validator = Draft202012Validator(schema)
validator.validate({"transactions": [{
    "code": "one", "account": "bank", "amount": "14.70", "date": "2026-12-13"
}]})
if validator.is_valid({"transactions": [{"amount": 14.70}]}):
    raise ValueError("Unexpected acceptance of incomplete transaction")
if validator.is_valid({"unknown": []}):
    raise ValueError("Unexpected table")
print("OpenAPI and exported Draft 2020-12 schema passed")
