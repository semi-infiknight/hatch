export interface Print {
  venue: string;
  soldPriceUsd: bigint;
  soldAt: Date;
}

export interface TwapOptions {
  windowDays: number;
  maxPrints: number;
  trimBps: number;
}

export const DEFAULT_TWAP: TwapOptions = { windowDays: 14, maxPrints: 60, trimBps: 500 };

export interface TwapResult {
  priceUsd: bigint;
  samples: number;
  oldest: Date | null;
  venueCount: number;
  rejected: number;
}

export function twap(prints: Print[], now: Date, options: TwapOptions = DEFAULT_TWAP): TwapResult {
  const cutoff = new Date(now.getTime() - options.windowDays * 86_400_000);
  const fresh = prints
    .filter((print) => print.soldAt >= cutoff && print.soldPriceUsd > 0n)
    .sort((left, right) => right.soldPriceUsd > left.soldPriceUsd ? 1 : right.soldPriceUsd < left.soldPriceUsd ? -1 : 0)
    .slice(0, options.maxPrints);

  if (fresh.length === 0) {
    return { priceUsd: 0n, samples: 0, oldest: null, venueCount: 0, rejected: prints.length };
  }

  const trim = Math.floor((fresh.length * options.trimBps) / 10_000);
  const trimmed = fresh.length - trim * 2 > 0 ? fresh.slice(trim, fresh.length - trim) : fresh;
  const sum = trimmed.reduce((acc, print) => acc + print.soldPriceUsd, 0n);
  const priceUsd = sum / BigInt(trimmed.length);
  const venues = new Set(trimmed.map((print) => print.venue));
  const oldest = trimmed.reduce((acc, print) => (print.soldAt < acc ? print.soldAt : acc), trimmed[0]!.soldAt);

  return {
    priceUsd,
    samples: trimmed.length,
    oldest,
    venueCount: venues.size,
    rejected: prints.length - trimmed.length,
  };
}
