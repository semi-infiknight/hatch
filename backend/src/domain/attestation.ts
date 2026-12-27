import { createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { ATTEST_DOMAIN, ATTEST_PAYLOAD_LEN, KIND } from './units.js';

export interface AttestationInput {
  reserve: Uint8Array;
  kind: keyof typeof KIND;
  itemPriceUsd: bigint;
  stockPriceUsd: bigint;
  inventoryDeltaUnits: bigint;
  clearsLiabilityUnits: bigint;
  quoteDelta: bigint;
  epoch: number;
  ts: bigint;
  nonce: bigint;
}

const domain = Buffer.from(ATTEST_DOMAIN, 'utf8');

export function encodePayload(input: AttestationInput): Uint8Array {
  if (input.reserve.length !== 32) throw new Error('reserve must be 32 bytes');
  const buffer = Buffer.alloc(ATTEST_PAYLOAD_LEN);
  let cursor = 0;
  domain.copy(buffer, cursor);
  cursor += domain.length;
  Buffer.from(input.reserve).copy(buffer, cursor);
  cursor += 32;
  buffer.writeUInt8(KIND[input.kind], cursor);
  cursor += 1;
  for (const value of [
    input.itemPriceUsd,
    input.stockPriceUsd,
    input.inventoryDeltaUnits,
    input.clearsLiabilityUnits,
    input.quoteDelta,
  ]) {
    buffer.writeBigUInt64LE(value, cursor);
    cursor += 8;
  }
  buffer.writeUInt32LE(input.epoch, cursor);
  cursor += 4;
  buffer.writeBigInt64LE(input.ts, cursor);
  cursor += 8;
  buffer.writeBigUInt64LE(input.nonce, cursor);
  cursor += 8;
  if (cursor !== ATTEST_PAYLOAD_LEN) throw new Error(`payload length ${cursor}`);
  return buffer;
}

export function decodePayload(bytes: Uint8Array): AttestationInput {
  const buffer = Buffer.from(bytes);
  if (buffer.length !== ATTEST_PAYLOAD_LEN) throw new Error('bad payload length');
  if (buffer.subarray(0, domain.length).toString('utf8') !== ATTEST_DOMAIN) {
    throw new Error('bad domain');
  }
  let cursor = domain.length;
  const reserve = buffer.subarray(cursor, cursor + 32);
  cursor += 32;
  const kindValue = buffer.readUInt8(cursor);
  cursor += 1;
  const kind = (Object.keys(KIND) as (keyof typeof KIND)[]).find(
    (key) => KIND[key] === kindValue,
  );
  if (!kind) throw new Error('bad kind');
  const itemPriceUsd = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const stockPriceUsd = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const inventoryDeltaUnits = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const clearsLiabilityUnits = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const quoteDelta = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const epoch = buffer.readUInt32LE(cursor);
  cursor += 4;
  const ts = buffer.readBigInt64LE(cursor);
  cursor += 8;
  const nonce = buffer.readBigUInt64LE(cursor);
  return {
    reserve: new Uint8Array(reserve),
    kind,
    itemPriceUsd,
    stockPriceUsd,
    inventoryDeltaUnits,
    clearsLiabilityUnits,
    quoteDelta,
    epoch,
    ts,
    nonce,
  };
}

export interface Ed25519Header {
  programId: string;
  dataHex: string;
}

const ED25519_PROGRAM = 'Ed25519SigVerify111111111111111111111111111';

export function buildEd25519Instruction(payload: Uint8Array, signature: Uint8Array, publicKey: Uint8Array): Ed25519Header {
  if (signature.length !== 64) throw new Error('signature must be 64 bytes');
  if (publicKey.length !== 32) throw new Error('public key must be 32 bytes');
  const header = Buffer.alloc(16);
  header.writeUInt8(1, 0);
  header.writeUInt8(0, 1);
  const signatureOffset = 16;
  const publicKeyOffset = signatureOffset + 64;
  const messageOffset = publicKeyOffset + 32;
  header.writeUInt16LE(signatureOffset, 2);
  header.writeUInt16LE(0xffff, 4);
  header.writeUInt16LE(publicKeyOffset, 6);
  header.writeUInt16LE(0xffff, 8);
  header.writeUInt16LE(messageOffset, 10);
  header.writeUInt16LE(payload.length, 12);
  header.writeUInt16LE(0xffff, 14);
  const data = Buffer.concat([header, Buffer.from(signature), Buffer.from(publicKey), Buffer.from(payload)]);
  return { programId: ED25519_PROGRAM, dataHex: data.toString('hex') };
}

export interface SignerKey {
  publicKey: Uint8Array;
  secretKey: Uint8Array;
}

export function signerFromPkcs8(pkcs8: Uint8Array): SignerKey {
  const privateKey = createPrivateKey({ key: Buffer.from(pkcs8), format: 'der', type: 'pkcs8' });
  const publicKeyDer = createPublicKey(privateKey).export({ format: 'der', type: 'spki' });
  return {
    publicKey: new Uint8Array(publicKeyDer.subarray(publicKeyDer.length - 32)),
    secretKey: new Uint8Array(pkcs8),
  };
}

export function signPayload(payload: Uint8Array, secretKey: Uint8Array): Uint8Array {
  const privateKey = createPrivateKey({ key: Buffer.from(secretKey), format: 'der', type: 'pkcs8' });
  return new Uint8Array(sign(null, Buffer.from(payload), privateKey));
}

export function buildAttestationInstruction(tag: number, payload: Uint8Array, signature: Uint8Array): Uint8Array {
  const data = Buffer.alloc(1 + payload.length + signature.length);
  data.writeUInt8(tag, 0);
  Buffer.from(payload).copy(data, 1);
  Buffer.from(signature).copy(data, 1 + payload.length);
  return new Uint8Array(data);
}
