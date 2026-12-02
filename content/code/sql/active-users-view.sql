CREATE VIEW active_users AS
SELECT
  DATE_TRUNC('month', seen_at)::DATE AS month,
  COUNT(DISTINCT user_id) AS users
FROM visits
WHERE duration_ms / 1000 > 30
GROUP BY 1;

CREATE INDEX idx_visits ON visits (seen_at, user_id);
