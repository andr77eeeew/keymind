DELETE FROM sessions
WHERE expires_at < CURRENT_TIMESTAMP - INTERVAL '30 days'
  AND NOT EXISTS (
    SELECT 1
    FROM pinned_sessions AS p
    WHERE p.session_id = sessions.id
  );
