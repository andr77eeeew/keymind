SELECT
  p.title,
  p.data ->> 'author' AS author,
  (p.data -> 'stats' ->> 'views')::INT AS views
FROM posts AS p
WHERE p.data @> '{"tags": ["sql"], "draft": false}'
ORDER BY views DESC NULLS LAST;
