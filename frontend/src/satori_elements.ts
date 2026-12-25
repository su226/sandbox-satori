export type AttrValue = boolean | string;

export interface Element {
  tag: string;
  attrs: Map<string, AttrValue>;
  children: Element[];
}

export function text(content: string): Element {
  const attrs = new Map();
  attrs.set("content", content);
  return {
    tag: "text",
    attrs,
    children: [],
  };
}

function formatAttrs(element: Element): string {
  return Array.from(element.attrs.entries())
    .map(([key, value]) => {
      if (value === true) {
        return ` ${key}`;
      } else if (value === false) {
        return ` no-${key}`;
      } else {
        return ` ${key}="${escape(value, true)}"`;
      }
    })
    .join("");
}

export function dump(element: Element | Element[]): string {
  if (Array.isArray(element)) {
    return element.map(dump).join("");
  }
  if (element.tag === "text") {
    const text = element.attrs.get("content");
    return typeof text === "string" ? escape(text) : "";
  }
  if (!element.children.length) {
    return `<${element.tag}${formatAttrs(element)}/>`;
  }
  return `<${element.tag}${formatAttrs(element)}>${dump(element.children)}</${element.tag}>`;
}

const TAG_REGEX = /(?<comment><!--[\s\S]*?-->)|(?<tag><(\/?)([^!\s>/]*)([^>]*?)\s*(\/?)>)/;
const ATTR_REGEX = /([^\s=]+)(?:="(?<value1>[^"]*)"|='(?<value2>[^']*)')?/g;
const UNESCAPE_DEC_REGEX = /&#(\d+);/g;
const UNESCAPE_HEX_REGEX = /&#x([0-9a-f]+);/g;
const UNESCAPE_AMP_REGEX = /&(amp|#38|#x26);/g;
const TRIM_START_REGEX = /^\s*\n\s*/;
const TRIM_END_REGEX = /\s*\n\s*$/;

export function escape(src: string, inline: boolean = false): string {
  src = src.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;");
  return inline ? src.replace('"', "&quot;") : src;
}

export function unescape(src: string): string {
  src = src.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", '"');
  src = src.replaceAll(UNESCAPE_DEC_REGEX, (val) => {
    const code = parseInt(val);
    return code == 38 ? val : String.fromCodePoint(code);
  });
  src = src.replaceAll(UNESCAPE_HEX_REGEX, (val) => {
    const code = parseInt(val, 16);
    return code == 38 ? val : String.fromCodePoint(code);
  });
  return src.replaceAll(UNESCAPE_AMP_REGEX, "&");
}

type TokenPosition = "OPEN" | "CLOSE" | "EMPTY";

interface Token {
  name: string;
  position: TokenPosition;
  extra: string;
}

type TokenLike = string | Token;

interface TokenTree {
  token: Token;
  children: TokenTreeLike[];
}

type TokenTreeLike = string | TokenTree;

export function parse(src: string): Element[] {
  const lexed = lex_tokens(src);
  const folded = fold_tokens(lexed);
  return parse_tokens(folded);
}

function lex_tokens(src: string): TokenLike[] {
  const tokens = [];
  let tagMatch;
  while ((tagMatch = TAG_REGEX.exec(src))) {
    let content = unescape(src.slice(0, tagMatch.index));
    content = content.replace(TRIM_START_REGEX, "");
    content = content.replace(TRIM_END_REGEX, "");
    if (content.length) {
      tokens.push(content);
    }

    src = src.slice(tagMatch.index + tagMatch[0].length);
    if (tagMatch.groups!["comment"]) {
      continue;
    }
    const [, , , close, tag, extra, empty] = tagMatch;
    let position;
    if (close.length) {
      position = "CLOSE" as const;
    } else if (empty.length) {
      position = "EMPTY" as const;
    } else {
      position = "OPEN" as const;
    }
    tokens.push({
      name: tag,
      position,
      extra,
    });
  }

  let content = unescape(src);
  content = content.replace(TRIM_START_REGEX, "");
  content = content.replace(TRIM_END_REGEX, "");
  if (content.length) {
    tokens.push(content);
  }

  return tokens;
}

function fold_tokens(tokens: TokenLike[]): TokenTreeLike[] {
  const stack: TokenTree[] = [
    {
      token: {
        name: "",
        position: "OPEN",
        extra: "",
      },
      children: [],
    },
  ];

  for (const token of tokens) {
    if (typeof token === "string") {
      stack.at(-1)!.children.push(token);
    } else if (token.position === "CLOSE") {
      if (stack.length > 1 && stack.at(-1)!.token.name === token.name) {
        stack.pop();
      }
    } else if (token.position === "OPEN") {
      let tree = {
        token,
        children: [],
      };
      stack.at(-1)!.children.push(tree);
      stack.push(tree);
    } else {
      stack.at(-1)!.children.push({
        token,
        children: [],
      });
    }
  }

  return stack[0].children;
}

function parse_tokens(tokens: TokenTreeLike[]): Element[] {
  const result: Element[] = [];

  for (const token of tokens) {
    if (typeof token === "string") {
      result.push(text(token));
      continue;
    }
    const attrs = new Map();
    let attrMatch;
    while ((attrMatch = ATTR_REGEX.exec(token.token.extra))) {
      const key = attrMatch[1];
      const value = attrMatch.groups!["value1"] ?? attrMatch.groups!["value2"];
      if (value !== undefined) {
        attrs.set(key, unescape(value));
      } else if (key.startsWith("no-")) {
        attrs.set(key.slice(3), false);
      } else {
        attrs.set(key, true);
      }
    }
    result.push({
      tag: token.token.name,
      attrs,
      children: parse_tokens(token.children),
    });
  }

  return result;
}

export function preview(message: string | Element[]): string {
  const parsed = typeof message === "string" ? parse(message) : message;
  let preview = "";

  function visit(element: Element) {
    if (element.tag === "text") {
      preview += element.attrs.get("content") ?? "";
    } else if (element.tag === "br") {
      preview += " ";
    } else if (element.tag === "at") {
      const name = element.attrs.get("name");
      preview += name ? `@${name}` : "";
    } else if (element.tag === "sharp") {
      const name = element.attrs.get("name");
      preview += name ? `#${name}` : "";
    } else if (element.tag === "img") {
      preview += "[图片]";
    } else if (element.tag === "video") {
      preview += "[视频]";
    } else if (element.tag === "audio") {
      preview += "[音频]";
    } else if (element.tag === "file") {
      preview += "[文件]";
    } else {
      render(element.children);
    }
  }

  function render(elements: Element[]) {
    for (const element of elements) {
      visit(element);
    }
  }

  render(parsed);
  return preview;
}
