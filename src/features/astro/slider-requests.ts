// One operation in flight and at most one waiting value, including the end of a gesture.
export class SliderRequests {
  private waiting: number | null = null;
  private active: number | null = null;
  private lastStarted = -Infinity;

  private readonly interval: number;

  constructor(interval: number) {
    this.interval = interval;
  }

  queue(value: number) {
    this.waiting = value === this.active ? null : value;
  }

  get pending() {
    return this.active !== null || this.waiting !== null;
  }

  delay(now: number) {
    return this.active === null && this.waiting !== null
      ? Math.max(0, this.lastStarted + this.interval - now)
      : null;
  }

  start(now: number) {
    if (this.delay(now) !== 0) return null;
    this.active = this.waiting;
    this.waiting = null;
    this.lastStarted = now;
    return this.active;
  }

  finish(accepted: boolean) {
    this.active = null;
    if (!accepted) this.cancel();
    return this.waiting !== null;
  }

  cancel() {
    this.waiting = null;
  }
}
