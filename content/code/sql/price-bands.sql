SELECT
  CASE
    WHEN price < 10 THEN 'cheap'
    WHEN price <= 100 THEN 'normal'
    ELSE 'expensive'
  END AS band,
  COUNT(*) AS products,
  MIN(price) || ' - ' || MAX(price) AS prices
FROM products
GROUP BY 1;
