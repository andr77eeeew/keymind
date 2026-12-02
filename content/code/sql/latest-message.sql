SELECT room_id, author, body
FROM (
  SELECT
    m.*,
    ROW_NUMBER() OVER (PARTITION BY room_id ORDER BY id DESC) AS rn
  FROM messages AS m
) AS ranked
WHERE rn = 1 AND body <> '';
