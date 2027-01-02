// A page port that two programs use in turn: the target and a foreign program. A real server, not `page.route`:
// Playwright turns the browser cache off while a route is active.
import * as http from 'node:http';
import type { AddressInfo } from 'node:net';

import type { RunningTarget } from '../fixtures/target';

/** The answer of the foreign program: the browser may keep it for a long time. */
const LONG_CACHE = { 'content-type': 'application/json', 'cache-control': 'public, max-age=864000, immutable' };

export class SharedPort {
  /** Paths that the program on the port answered since the last change of the program. */
  paths: string[] = [];
  private foreign = false;
  private readonly server = http.createServer((req, res) => this.answer(req, res));

  constructor(private readonly target: RunningTarget) {}

  async listen(): Promise<string> {
    await new Promise<void>((resolve) => this.server.listen(0, '127.0.0.1', resolve));
    return `http://127.0.0.1:${(this.server.address() as AddressInfo).port}`;
  }

  async close(): Promise<void> {
    this.server.closeAllConnections();
    await new Promise((resolve) => this.server.close(resolve));
  }

  foreignAnswers(on: boolean): void {
    this.foreign = on;
    this.paths = [];
  }

  private answer(req: http.IncomingMessage, res: http.ServerResponse): void {
    this.paths.push(new URL(req.url ?? '/', this.target.origin).pathname);
    if (this.foreign) return void res.writeHead(200, LONG_CACHE).end('{}');
    this.passToTarget(req, res);
  }

  // The target accepts only its own address, so `Host` and `Origin` name the target.
  private passToTarget(req: http.IncomingMessage, res: http.ServerResponse): void {
    const headers = { ...req.headers, host: new URL(this.target.origin).host };
    if (req.headers.origin) headers.origin = this.target.origin;
    const up = http.request(this.target.origin + (req.url ?? '/'), { method: req.method, headers }, (reply) => {
      res.writeHead(reply.statusCode ?? 502, reply.headers);
      reply.pipe(res);
    });
    up.on('error', () => res.destroy());
    req.pipe(up);
  }
}
