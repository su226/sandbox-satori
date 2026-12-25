import z from "zod";

export const DialogUser = z.object({
  type: z.literal("user"),
  id: z.int(),
  name: z.string(),
  preview: z.nullable(z.string()),
  timestamp: z.iso.datetime(),
});
export type DialogUser = z.infer<typeof DialogUser>;

export const GuildPreview = z.object({
  channel_name: z.string(),
  message: z.string(),
});
export type GuildPreview = z.infer<typeof GuildPreview>;

export const DialogGuild = z.object({
  type: z.literal("guild"),
  id: z.int(),
  name: z.string(),
  preview: z.nullable(GuildPreview),
  timestamp: z.iso.datetime(),
});
export type DialogGuild = z.infer<typeof DialogGuild>;

export const Dialog = z.union([DialogUser, DialogGuild]);
export type Dialog = z.infer<typeof Dialog>;

export const Dialogs = z.array(Dialog);
export type Dialogs = z.infer<typeof Dialogs>;

export const Member = z.object({
  id: z.int(),
  name: z.string(),
});
export type Member = z.infer<typeof Member>;

export const Channel = z.object({
  id: z.int(),
  name: z.string(),
});
export type Channel = z.infer<typeof Channel>;

export interface ContextMenuPosition {
  x: number;
  y: number;
}
export const DEFAULT_CONTEXT_MENU_POSITION = { x: 0, y: 0 };
