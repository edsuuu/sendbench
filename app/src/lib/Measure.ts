import { invoke } from '@tauri-apps/api/core';
import { tick } from 'svelte';
import type { OpenedCollection, RequestNode } from './ipc';
import type { WorkspaceState } from './WorkspaceState.svelte';

interface SendMeasure {
  path: string;
  status: number | null;
  error: string | null;
  size_bytes: number;
  http_ms: number;
  visible_ms: number;
  scroll_frame_ms: number;
  scroll_frame_raw_ms: number;
}

export class Measure {
  static readonly SWITCHES = 20;
  static readonly PASSES = 7;
  static readonly SCROLL_FRAMES = 60;
  static readonly SCROLL_STEP_PX = 400;
  static readonly JUMPS = 30;
  static readonly FRAME_LIMIT_MS = 30_000;

  #workspace: WorkspaceState;
  #hidden = document.visibilityState === 'hidden';

  constructor(workspace: WorkspaceState) {
    this.#workspace = workspace;
  }

  async run(): Promise<void> {
    if (this.#hidden) this.#replaceFrames();
    try {
      await invoke('measure_report', { report: await this.#measure(), failed: false });
    } catch (error) {
      await invoke('measure_report', { report: { error: String(error) }, failed: true });
    }
  }

  async #measure(): Promise<object> {
    const started = performance.now();
    this.#workspace.show(await invoke<OpenedCollection>('measure_open'));
    await this.#painted();
    const openMs = performance.now() - started;

    const requests = this.#workspace.requests();
    const worstSwitchMs = await this.#worstSwitch(requests);
    const sends: SendMeasure[] = [];
    for (const request of requests) sends.push(await this.#measureSend(request));

    return {
      window_visible: !this.#hidden,
      requests: requests.length,
      open_ms: openMs,
      worst_switch_ms: worstSwitchMs,
      sends,
    };
  }

  async #worstSwitch(requests: RequestNode[]): Promise<number> {
    let worst = 0;
    for (let index = 0; index < Measure.SWITCHES; index++) {
      const started = performance.now();
      this.#workspace.select(requests[index % requests.length]!);
      await this.#painted();
      worst = Math.max(worst, performance.now() - started);
    }
    return worst;
  }

  async #measureSend(request: RequestNode): Promise<SendMeasure> {
    const visible = [await this.#send(request)];
    const passes: number[][] = [];
    const scroller = this.#scroller();
    if (scroller && scroller.scrollHeight > scroller.clientHeight) {
      passes.push(await this.#scrollFrames());
      while (passes.length < Measure.PASSES) {
        visible.push(await this.#send(request));
        passes.push(await this.#scrollFrames());
      }
    }
    const steps = passes[0]?.map((_, step) => passes.map((pass) => pass[step]!)) ?? [];
    const execution = this.#workspace.execution;
    return {
      path: request.path,
      status: execution?.response?.status ?? null,
      error: this.#workspace.sendError ?? execution?.error ?? null,
      size_bytes: execution?.response?.size_bytes ?? 0,
      http_ms: execution?.response?.elapsed_ms ?? 0,
      visible_ms: this.#median(visible),
      scroll_frame_ms: Math.max(0, ...steps.map((frames) => this.#median(frames))),
      scroll_frame_raw_ms: Math.max(0, ...steps.flat()),
    };
  }

  async #send(request: RequestNode): Promise<number> {
    this.#workspace.select(request);
    await this.#painted();
    const started = performance.now();
    await this.#workspace.send();
    await this.#painted();
    return performance.now() - started;
  }

  async #scrollFrames(): Promise<number[]> {
    const scroller = this.#scroller()!;
    const frames: number[] = [];
    let previous = await this.#frame();
    const advance = async (top: number) => {
      scroller.scrollTop = top;
      if (this.#hidden) scroller.dispatchEvent(new Event('scroll'));
      const now = await this.#frame();
      frames.push(now - previous);
      previous = now;
    };
    for (let step = 1; step <= Measure.SCROLL_FRAMES; step++) await advance(step * Measure.SCROLL_STEP_PX);
    for (let jump = 1; jump <= Measure.JUMPS; jump++) await advance((scroller.scrollHeight * jump) / Measure.JUMPS);
    return frames;
  }

  #scroller(): Element | null {
    return document.querySelector('.cm-scroller');
  }

  #median(values: number[]): number {
    return values.toSorted((left, right) => left - right)[Math.floor(values.length / 2)]!;
  }

  #replaceFrames(): void {
    const channel = new MessageChannel();
    const callbacks: FrameRequestCallback[] = [];
    channel.port1.onmessage = () => {
      callbacks.shift()?.(performance.now());
      document.body.getBoundingClientRect();
    };
    window.requestAnimationFrame = (callback) => {
      callbacks.push(callback);
      channel.port2.postMessage(null);
      return 0;
    };
  }

  #frame(): Promise<number> {
    return new Promise((resolve, reject) => {
      const stopped = () => reject(new Error(`a janela não desenha (${document.visibilityState})`));
      const timer = setTimeout(stopped, Measure.FRAME_LIMIT_MS);
      requestAnimationFrame(() => {
        clearTimeout(timer);
        resolve(performance.now());
      });
    });
  }

  async #painted(): Promise<void> {
    await tick();
    await this.#frame();
    await this.#frame();
  }
}
