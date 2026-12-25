import { alpha, Box, Button, darken, lighten, Link, styled, Typography } from "@mui/material";
import { createElement, useMemo, type PointerEvent, type ReactNode } from "react";
import { parse, preview, type Element } from "../satori_elements";
import { Download } from "@mui/icons-material";

export interface Sender {
  name: string;
  avatar: ReactNode;
}

export interface MessageDisplayProps {
  sender: Sender | null;
  content: string;
  timestamp: string | null;
  deleted: boolean;
  onContextMenu: (event: PointerEvent<HTMLDivElement>) => void;
}

const STYLE_TAGS = ["b", "strong", "i", "em", "u", "ins", "s", "del", "code"];
const MENTION_TAGS = ["at", "sharp"];
const MEDIA_TAGS = ["img", "video", "audio", "file"];
const INTERNAL_LINK_RE = /^internal:sandbox\/0\/([0-9a-f]{64})$/;
const Spoiler = styled("span")(({ theme }) => ({
  backgroundColor: theme.palette.mode === "dark" ? "white" : "black",
  color: "transparent",
  "&:hover": {
    color: theme.palette.mode === "dark" ? "black" : "white",
  },
}));
const Mention = styled("span")(({ theme }) => ({
  display: "inline-block",
  padding: "0 0.25rem",
  lineHeight: "1.3em",
  borderRadius: theme.shape.borderRadius,
  color: theme.palette.primary.main,
  backgroundColor:
    theme.palette.mode === "dark"
      ? alpha(darken(theme.palette.primary.dark, 0.7), 0.5)
      : alpha(lighten(theme.palette.primary.light, 0.6), 0.3),
}));
const Quote = styled("div")(({ theme }) => ({
  padding: theme.spacing(0, 0.25),
  borderRadius: theme.shape.borderRadius,
  backgroundColor: theme.palette.mode === "dark" ? "rgba(255,255,255,.1)" : "rgba(0,0,0,.1)",
  borderLeftWidth: 3,
  borderLeftStyle: "solid",
  borderLeftColor: theme.palette.mode === "dark" ? "rgba(255,255,255,.1)" : "rgba(0,0,0,.1)",
  overflow: "hidden",
  whiteSpace: "nowrap",
  textOverflow: "ellipsis",
}));
const Author = styled("span")({
  opacity: 0.5,
});

function display(elements: Element[]): ReactNode[] {
  return elements.flatMap((element, index) => {
    if (element.tag === "text") {
      return element.attrs.get("content");
    } else if (element.tag === "br") {
      return <br key={`${index}-br`} />;
    } else if (STYLE_TAGS.includes(element.tag)) {
      return createElement(
        element.tag,
        { key: `${index}-${element.tag}` },
        display(element.children),
      );
    } else if (element.tag === "spl") {
      return <Spoiler key={`${index}-spl`}>{display(element.children)}</Spoiler>;
    } else if (element.tag === "a") {
      const href = element.attrs.get("href");
      if (typeof href !== "string") {
        return <>{display(element.children)}</>;
      }
      return (
        <Link key={`${index}-a`} href={href} target="_blank" rel="noreferrer noopener">
          {display(element.children)}
        </Link>
      );
    } else if (MENTION_TAGS.includes(element.tag)) {
      const name = element.attrs.get("name");
      if (typeof name !== "string") {
        return [];
      }
      const char = element.tag === "sharp" ? "#" : "@";
      return (
        <Mention key={`${index}-${element.tag}`}>
          {char}
          {name}
        </Mention>
      );
    } else if (MEDIA_TAGS.includes(element.tag)) {
      const src = element.attrs.get("src");
      if (typeof src !== "string") {
        return [];
      }
      const match = INTERNAL_LINK_RE.exec(src);
      if (!match) {
        return [];
      }
      const href = `/api/download/${match[1]}`;
      if (element.tag === "img") {
        return <img key={`${index}-img`} src={href} />;
      } else if (element.tag === "video") {
        return (
          <video key={`${index}-video`} controls>
            <source src={href} />
          </video>
        );
      } else if (element.tag === "audio") {
        return (
          <audio key={`${index}-audio`} controls>
            <source src={href} />
          </audio>
        );
      } else if (element.tag === "file") {
        return (
          <Button
            key={`${index}-file`}
            variant="outlined"
            className="file"
            component="a"
            href={href}
            startIcon={<Download />}
          >
            文件
          </Button>
        );
      }
    } else {
      return <>{display(element.children)}</>;
    }
  });
}

export default function MessageDisplay(props: MessageDisplayProps) {
  const [quote, content] = useMemo(() => {
    const parsed = parse(props.content);
    const quote = parsed.find((x) => x.tag === "quote");
    const parsedNoQuote = parsed.filter((x) => x.tag !== "quote");
    let quoteEl = null;
    if (quote !== undefined) {
      const authorEl = quote.children.find((x) => x.tag === "author");
      const childrenNoAuthor = quote.children.filter((x) => x.tag !== "author");
      const author = authorEl?.attrs.get("name") ?? "未知";
      quoteEl = (
        <Quote>
          <Author>{author}: </Author>
          {preview(childrenNoAuthor)}
        </Quote>
      );
    }
    return [quoteEl, display(parsedNoQuote)];
  }, [props.content]);
  let timestamp = null;
  if (props.timestamp !== null) {
    const date = new Date(props.timestamp);
    timestamp = `${date.getHours().toString().padStart(2, "0")}:${date.getMinutes().toString().padStart(2, "0")}`;
  }
  return (
    <Box
      sx={{
        mx: 1,
        my: 0.5,
        display: "grid",
        gridTemplateAreas: '"avatar user" "avatar message"',
        gridTemplateRows: "auto 1fr",
        gridTemplateColumns: "48px 1fr",
      }}
      onContextMenu={props.onContextMenu}
    >
      {props.sender && (
        <>
          <Typography variant="body2" sx={{ gridArea: "user" }}>
            {props.sender.name}
          </Typography>
          <Box sx={{ gridArea: "avatar" }}>{props.sender.avatar}</Box>
        </>
      )}
      <Box
        sx={(theme) => ({
          gridArea: "message",
          justifySelf: "start",
          px: 1,
          py: 0.5,
          borderRadius: 1,
          backgroundColor:
            theme.palette.mode === "dark" ? theme.palette.grey[900] : theme.palette.grey[100],
          flexShrink: 1,
          display: "flex",
          flexDirection: "column",
          opacity: props.deleted ? 0.5 : 1,
          maxWidth: "min(100%, 600px)",
          overflow: "hidden",
        })}
      >
        {quote}
        <Typography
          component="div"
          sx={{
            whiteSpace: "pre-wrap",
            "& img, & video": { maxWidth: 200, maxHeight: 200 },
            "& img, & video, & audio, & .file": { display: "block" },
          }}
        >
          {content}
        </Typography>
        <Typography
          component="div"
          variant="body2"
          sx={(theme) => ({ color: theme.palette.text.disabled, textAlign: "end" })}
        >
          {timestamp}
        </Typography>
      </Box>
    </Box>
  );
}
