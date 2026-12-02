BEGIN;

UPDATE accounts SET balance = balance - 250.00
WHERE id = 1 AND balance >= 250.00;

UPDATE accounts SET balance = balance + 250.00
WHERE id = 2;

INSERT INTO transfers (source, target, amount) VALUES (1, 2, 250.00);

COMMIT;
