import z from "zod";
import type { Connector } from "./events";
import { dump, text, type Element } from "./satori_elements";
import type { NodeType, TextType } from "@tiptap/react";

const UploadResult = z.record(z.string(), z.string());

function convertTiptapToSatori(nodes: (NodeType | TextType)[]): Element[] {
  const output: Element[] = [];
  for (const node of nodes) {
    if (node.type === "text") {
      const textNode = node as TextType;
      let root = text(textNode.text);
      for (const mark of textNode.marks ?? []) {
        console.log(mark.type);
        if (mark.type === "bold") {
          root = { tag: "b", attrs: new Map(), children: [root] };
        } else if (mark.type === "italic") {
          root = { tag: "i", attrs: new Map(), children: [root] };
        } else if (mark.type === "underline") {
          root = { tag: "u", attrs: new Map(), children: [root] };
        } else if (mark.type === "strike") {
          root = { tag: "s", attrs: new Map(), children: [root] };
        } else if (mark.type === "spoiler") {
          root = { tag: "spl", attrs: new Map(), children: [root] };
        } else if (mark.type === "code") {
          root = { tag: "code", attrs: new Map(), children: [root] };
        } else if (mark.type === "superscript") {
          root = { tag: "sup", attrs: new Map(), children: [root] };
        } else if (mark.type === "subscript") {
          root = { tag: "sub", attrs: new Map(), children: [root] };
        } else if (mark.type === "link") {
          const attrs = new Map();
          attrs.set("href", mark.attrs.href);
          root = { tag: "a", attrs, children: [root] };
        } else {
          console.log("Unsupported mark:", mark);
        }
      }
      output.push(root);
    } else {
      const otherNode = node as NodeType;
      if (otherNode.type === "paragraph") {
        output.push(...convertTiptapToSatori(otherNode.content ?? []));
        output.push({ tag: "br", attrs: new Map(), children: [] });
      } else if (otherNode.type === "mention") {
        if (otherNode.attrs.mentionSuggestionChar === "@") {
          const attrs = new Map();
          attrs.set("id", otherNode.attrs.id);
          output.push({ tag: "at", attrs, children: [] });
        } else if (otherNode.attrs.mentionSuggestionChar === "#") {
          const attrs = new Map();
          attrs.set("id", otherNode.attrs.id);
          output.push({ tag: "sharp", attrs, children: [] });
        }
      } else if (otherNode.type === "image") {
        const attrs = new Map();
        attrs.set("src", otherNode.attrs.src);
        output.push({ tag: "img", attrs, children: [] });
      } else if (otherNode.type === "file-chip") {
        const attrs = new Map();
        attrs.set("src", otherNode.attrs.src);
        output.push({ tag: otherNode.attrs.type, attrs, children: [] });
      } else {
        console.log("Unsupported node:", otherNode);
      }
    }
  }
  return output;
}

function extractAttachments(elements: Element[]): string[] {
  const output: string[] = [];
  for (const element of elements) {
    if (["img", "video", "audio", "file"].includes(element.tag)) {
      const src = element.attrs.get("src");
      if (typeof src === "string") {
        output.push(src);
      }
    } else {
      output.push(...extractAttachments(element.children));
    }
  }
  return output;
}

function getUuidFromBlobUrl(url: string): string {
  const splited = url.split("/");
  return splited[splited.length - 1];
}

function setAttachmentsUrl(elements: Element[], attachments: Record<string, string>) {
  for (const element of elements) {
    if (["img", "video", "audio", "file"].includes(element.tag)) {
      const src = element.attrs.get("src");
      if (typeof src === "string") {
        element.attrs.set("src", attachments[getUuidFromBlobUrl(src)]);
      }
    } else {
      setAttachmentsUrl(element.children, attachments);
    }
  }
}

export async function prepareMessage(connector: Connector, content: (NodeType | TextType)[]): Promise<string> {
  const elements = convertTiptapToSatori(content);
  const attachments = extractAttachments(elements);
  if (attachments.length) {
    const files = new FormData();
    for (const attachment of attachments) {
      const response = await fetch(attachment);
      const blob = await response.blob();
      files.append(getUuidFromBlobUrl(attachment), blob);
    }
    const result = await connector.request("upload", files, UploadResult);
    if (!result.success) {
      throw new Error(`${result.code}: ${result.message}`);
    }
    setAttachmentsUrl(elements, result.data);
  }
  return dump(elements);
}
