WITH actions AS (
    INSERT INTO catalog.actions(code) VALUES ('read'),('write'),('history') RETURNING id,code
)
INSERT INTO catalog.action_targets
    SELECT id,'table' FROM actions UNION ALL
    SELECT id,'column' FROM actions WHERE code IN ('read','write');
