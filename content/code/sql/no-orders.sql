SELECT u.id, COALESCE(u.nickname, u.email) AS label
FROM users AS u
LEFT JOIN orders AS o
  ON o.user_id = u.id
  AND o.status NOT IN ('cancelled', 'draft')
WHERE o.id IS NULL
  AND u.email LIKE '%@example.com';
