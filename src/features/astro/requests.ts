export type AstroView = "controls" | "settings";

type Request = {
  continuous: boolean;
  send: (isCurrent: () => boolean) => Promise<boolean>;
  resolve: (accepted: boolean) => void;
};

export type RequestClock<Timer> = {
  now: () => number;
  schedule: (task: () => void, delay: number) => Timer;
  cancel: (timer: Timer) => void;
};

export class AstroRequests<Timer> {
  private readonly waiting = new Map<string, Request>();
  private view: AstroView | null = null;
  private epoch = 0;
  private active = false;
  private lastContinuous = -Infinity;
  private timer: Timer | null = null;

  private readonly interval: number;
  private readonly clock: RequestClock<Timer>;
  private readonly documentVisible: () => boolean;

  constructor(
    interval: number,
    clock: RequestClock<Timer>,
    documentVisible: () => boolean,
  ) {
    this.interval = interval;
    this.clock = clock;
    this.documentVisible = documentVisible;
  }

  setView(view: AstroView | null) {
    if (this.view === view) return;
    this.view = view;
    this.invalidate();
  }

  submit(
    view: AstroView,
    control: string,
    continuous: boolean,
    send: Request["send"],
  ) {
    if (this.view !== view || !this.documentVisible())
      return Promise.resolve(false);

    return new Promise<boolean>((resolve) => {
      this.withdraw(control);
      this.waiting.set(control, { continuous, send, resolve });
      this.drain();
    });
  }

  cancel(control: string) {
    this.withdraw(control);
    this.drain();
  }

  invalidate() {
    ++this.epoch;
    for (const request of this.waiting.values()) request.resolve(false);
    this.waiting.clear();
    this.clearTimer();
  }

  private withdraw(control: string) {
    this.waiting.get(control)?.resolve(false);
    this.waiting.delete(control);
  }

  private clearTimer() {
    if (this.timer !== null) this.clock.cancel(this.timer);
    this.timer = null;
  }

  private drain() {
    this.clearTimer();
    if (this.active || this.view === null) return;
    if (!this.documentVisible()) {
      this.invalidate();
      return;
    }
    const next = this.waiting.entries().next();
    if (next.done) return;

    const [control, request] = next.value;
    const now = this.clock.now();
    const delay = request.continuous
      ? this.lastContinuous + this.interval - now
      : 0;
    if (delay > 0) {
      this.timer = this.clock.schedule(() => this.drain(), Math.ceil(delay));
      return;
    }

    this.waiting.delete(control);
    const epoch = this.epoch;
    this.active = true;
    if (request.continuous) this.lastContinuous = now;
    void this.dispatch(request, epoch);
  }

  private async dispatch(request: Request, epoch: number) {
    const isCurrent = () => this.epoch === epoch && this.documentVisible();
    let accepted = false;
    try {
      if (isCurrent()) accepted = await request.send(isCurrent);
    } catch {
      accepted = false;
    } finally {
      // Keep the slot reserved until the submitted IPC settles, even if the
      // interaction was invalidated and the user has already returned.
      this.active = false;
      request.resolve(accepted && isCurrent());
      this.drain();
    }
  }
}
