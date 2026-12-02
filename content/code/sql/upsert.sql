INSERT INTO settings (user_id, name, value)
VALUES
  (42, 'theme', 'dark'),
  (42, 'font-size', '16')
ON CONFLICT (user_id, name)
DO UPDATE SET value = EXCLUDED.value, updated_at = NOW()
RETURNING *;
