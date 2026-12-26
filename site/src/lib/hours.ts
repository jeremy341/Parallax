/** The exported day has counted seconds per short bin; the home page's graph draws them per hour, like the dashboard. */
export function hourlyBins(bins: readonly { counted: number }[], binSeconds: number): number[] {
  const each = 3600 / binSeconds;
  return Array.from({ length: Math.ceil(bins.length / each) }, (_, h) => bins.slice(h * each, (h + 1) * each).reduce((sum, bin) => sum + bin.counted, 0));
}
