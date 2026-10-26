-- Requires --enable-gpu-service-tracing in the isolated Chromium launch.
-- Measures wall time inside Chromium's GL wrapper, including ANGLE/driver work.
CREATE PERFETTO VIEW capture_calls AS
SELECT * FROM slice
WHERE ts >= (SELECT ts FROM slice WHERE name='NELINKA_CAPTURE_BEGIN' LIMIT 1)
  AND ts+dur <= (SELECT ts FROM slice WHERE name='NELINKA_CAPTURE_END' LIMIT 1)
  AND dur>=0;

SELECT name,count(*) AS calls,round(avg(dur)/1e6,3) AS mean_ms,
  round(max(dur)/1e6,3) AS max_ms
FROM capture_calls WHERE name GLOB 'Trace*API::*'
GROUP BY name ORDER BY max(dur) DESC LIMIT 20;

WITH deletions AS (
 SELECT *,row_number() OVER (ORDER BY ts) AS n FROM capture_calls
 WHERE name='TraceGLAPI::glDeleteSemaphoresEXT'
), slow AS (
 SELECT *,lag(n) OVER (ORDER BY ts) AS previous_slow_n
 FROM deletions WHERE dur>10000000
)
SELECT d.n AS deletion_number,d.n-d.previous_slow_n AS deletions_since_last,
  round(d.dur/1e6,3) AS deletion_ms,p.name AS enclosing_slice,
  round(p.dur/1e6,3) AS enclosing_ms
FROM slow d LEFT JOIN slice p ON p.id=d.parent_id ORDER BY d.ts;

SELECT name,value FROM stats WHERE severity='error' AND value>0;
