import z from "zod";

const AuthorizedEvent = z.object({
  type: z.literal("authorized"),
});

export const GuildCreatedEvent = z.object({
  type: z.literal("guild-created"),
  guild_id: z.int(),
  name: z.string(),
  timestamp: z.iso.datetime(),
});
export type GuildCreatedEvent = z.infer<typeof GuildCreatedEvent>;

export const ChannelCreatedEvent = z.object({
  type: z.literal("channel-created"),
  guild_id: z.int(),
  channel_id: z.int(),
  name: z.string(),
  timestamp: z.iso.datetime(),
});
export type ChannelCreatedEvent = z.infer<typeof ChannelCreatedEvent>;

export const UserCreatedEvent = z.object({
  type: z.literal("user-created"),
  user_id: z.int(),
  name: z.string(),
  timestamp: z.iso.datetime(),
});
export type UserCreatedEvent = z.infer<typeof UserCreatedEvent>;

export const MemberAddedEvent = z.object({
  type: z.literal("member-added"),
  guild_id: z.int(),
  user_id: z.int(),
  name: z.string(),
  timestamp: z.iso.datetime(),
});
export type MemberAddedEvent = z.infer<typeof MemberAddedEvent>;

export const MemberRemovedEvent = z.object({
  type: z.literal("member-removed"),
  guild_id: z.int(),
  user_id: z.int(),
  timestamp: z.iso.datetime(),
});
export type MemberRemovedEvent = z.infer<typeof MemberRemovedEvent>;

export const UserMessageCreatedEvent = z.object({
  type: z.literal("user-message-created"),
  user_id: z.int(),
  outgoing: z.boolean(),
  message_id: z.int(),
  content: z.string(),
  timestamp: z.iso.datetime(),
});
export type UserMessageCreatedEvent = z.infer<typeof UserMessageCreatedEvent>;

export const UserMessageDeletedEvent = z.object({
  type: z.literal("user-message-deleted"),
  user_id: z.int(),
  message_id: z.int(),
});
export type UserMessageDeletedEvent = z.infer<typeof UserMessageDeletedEvent>;

export const ChannelMessageCreatedEvent = z.object({
  type: z.literal("channel-message-created"),
  guild_id: z.int(),
  channel_id: z.int(),
  user_id: z.int(),
  user_name: z.string(),
  message_id: z.int(),
  channel_name: z.string(),
  content: z.string(),
  timestamp: z.iso.datetime(),
});
export type ChannelMessageCreatedEvent = z.infer<typeof ChannelMessageCreatedEvent>;

export const ChannelMessageDeletedEvent = z.object({
  type: z.literal("channel-message-deleted"),
  channel_id: z.int(),
  message_id: z.int(),
});
export type ChannelMessageDeletedEvent = z.infer<typeof ChannelMessageDeletedEvent>;

export const AnyEvent = z.union([
  AuthorizedEvent,
  GuildCreatedEvent,
  ChannelCreatedEvent,
  UserCreatedEvent,
  MemberAddedEvent,
  MemberRemovedEvent,
  UserMessageCreatedEvent,
  UserMessageDeletedEvent,
  ChannelMessageCreatedEvent,
  ChannelMessageDeletedEvent,
]);

function sleep(milliseconds: number) {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

type ConnectorStatus = "disconnected" | "connected" | "reconnecting";

const ErrorDetail = z.object({
  code: z.string(),
  message: z.string(),
});

export interface SuccessResult<T = unknown> {
  success: true;
  data: T;
}

export interface ErrorResult {
  success: false;
  code: string;
  message: string;
}

export type RequestResult<T = unknown> = SuccessResult<T> | ErrorResult;

export class Connector {
  target: EventTarget;
  promise: Promise<RequestResult<null>> | null;
  status: ConnectorStatus;
  token: string | null;

  constructor() {
    this.target = new EventTarget();
    this.promise = null;
    this.status = "disconnected";
    this.token = null;
  }

  on(type: string, callback: (event: CustomEvent<any>) => void) {
    this.target.addEventListener(type, callback as any);
  }

  off(type: string, callback: (event: CustomEvent<any>) => void) {
    this.target.removeEventListener(type, callback as any);
  }

  connect(token: string): Promise<RequestResult<null>> {
    if (this.status === "connected") {
      return new Promise((resolve) => resolve({ success: true, data: null }));
    }
    if (this.promise !== null) {
      return this.promise;
    }
    this.promise = new Promise<RequestResult<null>>((resolve) => {
      const ws = new WebSocket("/api/events");
      const timer = setTimeout(() => ws.close(1008, "Didn't receive authorized event."), 30000);
      ws.onopen = () => {
        ws.send(token);
      };
      ws.onmessage = (event) => {
        const parsed = AnyEvent.parse(JSON.parse(event.data));
        if (parsed.type === "authorized") {
          if (this.status !== "connected") {
            this.status = "connected";
            this.promise = null;
            clearTimeout(timer);
            resolve({ success: true, data: null });
            this.token = token;
            this.target.dispatchEvent(new CustomEvent("connect"));
          }
        } else {
          this.target.dispatchEvent(
            new CustomEvent(parsed.type, {
              detail: parsed,
            }),
          );
        }
      };
      const onclose = (reason: string) => {
        clearTimeout(timer);
        this.promise = null;
        this.token = null;
        let detail;
        try {
          detail = ErrorDetail.parse(JSON.parse(reason));
        } catch {
          detail = { code: "OTHER_ERROR", message: reason };
        }
        if (this.status === "disconnected") {
          resolve({ success: false, ...detail });
        } else if (this.status === "connected") {
          this.target.dispatchEvent(new CustomEvent("disconnect"));
          this.status = "reconnecting";
          sleep(1000).then(() => this.connect(token));
        } else {
          resolve({ success: false, ...detail });
          sleep(1000).then(() => this.connect(token));
        }
      };
      ws.onerror = (event) => onclose(event.toString());
      ws.onclose = (event) => onclose(event.reason);
    });
    return this.promise;
  }

  async request<T>(
    api: string,
    data: object | FormData | null = null,
    responseSchema: z.ZodType<T> | null = null,
  ): Promise<RequestResult<T>> {
    const headers: Record<string, string> = {
      Authorization: `Bearer ${this.token}`,
    };
    let body;
    if (data instanceof FormData) {
      body = data;
    } else {
      headers["Content-Type"] = "application/json";
      body = JSON.stringify(data ?? {});
    }
    const response = await fetch(`/api/${api}`, {
      method: "POST",
      headers,
      body,
    });
    if (response.status === 200) {
      if (responseSchema) {
        try {
          return { success: true, data: responseSchema.parse(await response.json()) };
        } catch (e) {
          return { success: false, code: "PARSE_ERROR", message: String(e) };
        }
      } else {
        return { success: true, data: await response.json() };
      }
    } else {
      const data = await response.text();
      try {
        return { success: false, ...ErrorDetail.parse(JSON.parse(data)) };
      } catch {
        return { success: false, code: "OTHER_ERROR", message: data };
      }
    }
  }
}
