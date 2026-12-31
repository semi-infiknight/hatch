export interface BinRange {
  minBinId: number;
  maxBinId: number;
  activeId: number;
}

export function binPrice(binId: number, binStep: number): number {
  if (binStep <= 0) throw new Error('binStep must be positive');
  return Math.pow(1 + binStep / 10_000, binId);
}

export function priceToBinId(price: number, binStep: number): number {
  if (price <= 0) throw new Error('price must be positive');
  if (binStep <= 0) throw new Error('binStep must be positive');
  return Math.round(Math.log(price) / Math.log(1 + binStep / 10_000));
}

export function bandToBins(
  floorPrice: number,
  capPrice: number,
  binStep: number,
  paddingBins = 2,
): BinRange {
  if (floorPrice <= 0 || capPrice <= 0) throw new Error('prices must be positive');
  if (capPrice < floorPrice) throw new Error('cap below floor');
  const minBinId = priceToBinId(floorPrice, binStep) - paddingBins;
  const maxBinId = priceToBinId(capPrice, binStep) + paddingBins;
  if (maxBinId - minBinId > 68) throw new Error('range too wide for a single position');
  return { minBinId, maxBinId, activeId: priceToBinId(Math.sqrt(floorPrice * capPrice), binStep) };
}

export function binStepFromBps(bps: number): number {
  return Math.max(1, Math.round(bps));
}
