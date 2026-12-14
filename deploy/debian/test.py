"""Exercise the installed binaries before backup and after physical restore."""
import json
import subprocess
import sys


def call(operation, **body):
    result = subprocess.run(
        ["/usr/local/bin/openlastro-cli", "call", operation],
        input=json.dumps(body), capture_output=True, text=True, check=True,
    )
    return json.loads(result.stdout)


if sys.argv[1] == "create":
    owner = call("get_identity")["client_id"]
    system = call("create_system", name="finance", destination="finance",
                  grant_self="manage_system")["id"]
    change = {"create_table": {"name": "samples", "columns": [{"name": "label", "type": "text"}]}}
    plan = call("plan_schema_change", system_id=system, changes=[change])
    call("apply_schema_change", system_id=system, plan_id=plan["plan_id"])
    call("grant_access", system_id=system, client_id=owner,
         tables=[{"name": "samples", "read": ["label"], "write": ["label"], "history": True}])
    call("write_batch", system_id=system, key="one", operations=[
        {"table": "samples", "op": "insert", "values": {"label": "synthetic"}}
    ])

system = call("list_systems")["systems"][0]["id"]
rows = call("query_records", system_id=system, table="samples", columns=["label"])["rows"]
assert len(rows) == 1 and rows[0]["label"] == "synthetic"
history = call("get_record_history", system_id=system, table="samples", id=rows[0]["_ol_id"])
assert history["events"][0]["after"]["label"] == "synthetic"
print("Package verification passed", sys.argv[1])
