export interface ReserveRecord {
  address: string;
  cluster: string;
  baseMint: string;
  quoteMint: string;
  brand: string;
  skuName: string;
  skuHash: string;
  tokensPerItem: bigint;
  status: number;
  createdAt: Date;
}

export interface TicketRecord {
  address: string;
  reserve: string;
  owner: string;
  units: bigint;
  tokensBurned: bigint;
  nonce: bigint;
  status: 'open' | 'sourced' | 'shipped' | 'cancelled';
  carrier?: string;
  trackingNumber?: string;
  createdAt: Date;
}

export interface Store {
  putReserve(record: ReserveRecord): void;
  listReserves(): ReserveRecord[];
  getReserve(address: string): ReserveRecord | undefined;
  putTicket(record: TicketRecord): void;
  listTickets(status?: TicketRecord['status']): TicketRecord[];
  getTicket(address: string): TicketRecord | undefined;
}

export class MemoryStore implements Store {
  private reserves = new Map<string, ReserveRecord>();
  private tickets = new Map<string, TicketRecord>();

  putReserve(record: ReserveRecord): void {
    this.reserves.set(record.address, record);
  }

  listReserves(): ReserveRecord[] {
    return [...this.reserves.values()];
  }

  getReserve(address: string): ReserveRecord | undefined {
    return this.reserves.get(address);
  }

  putTicket(record: TicketRecord): void {
    this.tickets.set(record.address, record);
  }

  listTickets(status?: TicketRecord['status']): TicketRecord[] {
    const all = [...this.tickets.values()];
    return status ? all.filter((ticket) => ticket.status === status) : all;
  }

  getTicket(address: string): TicketRecord | undefined {
    return this.tickets.get(address);
  }
}
