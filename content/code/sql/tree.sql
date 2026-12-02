WITH RECURSIVE tree AS (
  SELECT id, name, 0 AS depth
  FROM folders
  WHERE parent_id IS NULL
  UNION ALL
  SELECT f.id, f.name, t.depth + 1
  FROM folders AS f
  JOIN tree AS t ON f.parent_id = t.id
)
SELECT REPEAT('  ', depth) || name AS path
FROM tree;
