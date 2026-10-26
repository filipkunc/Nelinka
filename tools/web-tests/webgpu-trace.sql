-- Run with Perfetto trace_processor query -f tools/web-tests/webgpu-trace.sql TRACE.
-- Durations are host-thread trace slices, not isolated GPU execution time.
CREATE PERFETTO VIEW capture_bounds AS
SELECT
  (SELECT ts FROM slice WHERE name='NELINKA_CAPTURE_BEGIN' LIMIT 1) AS first_ts,
  (SELECT ts FROM slice WHERE name='NELINKA_CAPTURE_END' LIMIT 1) AS last_ts;

CREATE PERFETTO VIEW capture_slices AS
SELECT s.* FROM slice s,capture_bounds b
WHERE s.ts>=b.first_ts AND s.ts+s.dur<=b.last_ts AND s.dur>=0;

CREATE PERFETTO VIEW frame_gaps AS
SELECT ts,dur,lead(ts) OVER (PARTITION BY track_id ORDER BY ts)-ts AS gap_ns
FROM capture_slices WHERE name='FireAnimationFrame';

SELECT name,count(*) AS count,round(avg(dur)/1e6,3) AS mean_ms,
  round(max(dur)/1e6,3) AS max_ms
FROM capture_slices
WHERE name IN ('FireAnimationFrame','SkiaOutputSurfaceImplOnGpu::SwapBuffers','MajorGC','MinorGC')
GROUP BY name;

SELECT count(*) AS frame_intervals,
  round(avg(gap_ns)/1e6,3) AS mean_ms,
  round(max(gap_ns)/1e6,3) AS max_ms,
  sum(gap_ns>12000000) AS gaps_over_12ms
FROM frame_gaps WHERE gap_ns IS NOT NULL;

SELECT round((f.ts-b.first_ts)/1e6,3) AS gap_start_ms,
  round(f.gap_ns/1e6,3) AS gap_ms,
  (SELECT count(*) FROM capture_slices s
   WHERE s.name='SkiaOutputSurfaceImplOnGpu::SwapBuffers' AND s.dur>12000000
   AND s.ts<f.ts+f.gap_ns AND s.ts+s.dur>f.ts) AS overlapping_slow_swaps,
  (SELECT round(coalesce(max(s.dur),0)/1e6,3) FROM capture_slices s
   WHERE s.name IN ('MajorGC','MinorGC')
   AND s.ts<f.ts+f.gap_ns AND s.ts+s.dur>f.ts) AS overlapping_gc_max_ms
FROM frame_gaps f,capture_bounds b WHERE gap_ns>12000000 ORDER BY f.ts;

WITH swaps AS (
 SELECT ts,dur,row_number() OVER (ORDER BY ts) AS n FROM capture_slices
 WHERE name='SkiaOutputSurfaceImplOnGpu::SwapBuffers'
), slow AS (
 SELECT *,lag(n) OVER (ORDER BY ts) AS prev FROM swaps WHERE dur>12000000
)
SELECT n AS swap_number,n-prev AS swaps_since_last,
  round((ts-b.first_ts)/1e6,3) AS start_ms,round(dur/1e6,3) AS swap_ms
FROM slow,capture_bounds b ORDER BY ts;

SELECT name,value FROM stats WHERE severity='error' AND value>0;
