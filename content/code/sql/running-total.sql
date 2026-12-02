SELECT
  day,
  amount,
  SUM(amount) OVER (ORDER BY day) AS running_total,
  ROUND(AVG(amount) OVER (
    ORDER BY day ROWS BETWEEN 6 PRECEDING AND CURRENT ROW
  ), 2) AS week_average
FROM daily_sales;
