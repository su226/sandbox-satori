import { Avatar, CircularProgress, Divider } from "@mui/material";
import { useContext, useEffect, useRef, useState, type PointerEvent } from "react";
import z from "zod";
import ChatScroll from "../components/ChatScroll";
import ChatEdit, { type ChatEditRef } from "../components/ChatEdit";
import { useLocation, useNavigate, useParams } from "react-router";
import { Channels, Members, useConnector, useFullFetch } from "../contexts";
import type { ChannelMessageCreatedEvent, ChannelMessageDeletedEvent } from "../events";
import MessageDisplay from "../components/MessageDisplay";
import { SmartToy } from "@mui/icons-material";
import { prepareMessage } from "../send";
import { DEFAULT_CONTEXT_MENU_POSITION, type Member } from "../types";
import ChatContextMenu from "../components/ChatContextMenu";
import { preview } from "../satori_elements";

const ChannelMessage = z.object({
  id: z.int(),
  user_id: z.int(),
  user_name: z.string(),
  content: z.string(),
  created_at: z.iso.datetime(),
  updated_at: z.iso.datetime(),
  deleted: z.boolean(),
});
type ChannelMessage = z.infer<typeof ChannelMessage>;

const MessageListResult = z.object({
  messages: z.array(ChannelMessage),
  has_more: z.boolean(),
});

interface ChannelMessageDisplayProps {
  message: ChannelMessage;
  showSender: boolean;
  showTimestamp: boolean;
  onContextMenu: (event: PointerEvent<HTMLDivElement>) => void;
}

function ChannelMessageDisplay(props: ChannelMessageDisplayProps) {
  let sender = null;
  if (props.showSender) {
    if (props.message.user_id === 0) {
      sender = {
        name: "机器人",
        avatar: (
          <Avatar>
            <SmartToy />
          </Avatar>
        ),
      };
    } else {
      sender = {
        name: props.message.user_name,
        avatar: <Avatar>{props.message.user_name[0]}</Avatar>,
      };
    }
  }
  const timestamp = props.showTimestamp ? props.message.created_at : null;
  return (
    <MessageDisplay
      sender={sender}
      content={props.message.content}
      timestamp={timestamp}
      deleted={props.message.deleted}
      onContextMenu={props.onContextMenu}
    />
  );
}

export default function Channel() {
  const params = useParams();
  const guildId = parseInt(params.guild!);
  const channelId = parseInt(params.channel!);
  const [loading, setLoading] = useState<"top" | "bottom" | null>("bottom");
  const [isBegin, setIsBegin] = useState(true);
  const [isEnd, setIsEnd] = useState(true);
  const [messages, setMessages] = useState<ChannelMessage[]>([]);
  const connector = useConnector();
  const location = useLocation();
  const navigate = useNavigate();
  useFullFetch(
    async (connector) => {
      if (isEnd) {
        const result = await connector.request(
          "channel-message-list",
          { guild_id: guildId, channel_id: channelId },
          MessageListResult,
        );
        return [result, true] as const;
      } else {
        const result = await connector.request(
          "channel-message-list",
          {
            guild_id: guildId,
            channel_id: channelId,
            cursor: { direction: "prev", id: messages[messages.length - 1].id + 1 },
          },
          MessageListResult,
        );
        return [result, false] as const;
      }
    },
    ([data, isEnd]) => {
      if (!data.success) {
        if (data.code === "CHANNEL_NOT_FOUND") {
          navigate(`/app/guild/${guildId}`);
          return;
        } else {
          throw new Error(`${data.code}: ${data.message}`);
        }
      }
      setMessages(data.data.messages);
      setIsBegin(!data.data.has_more);
      setIsEnd(isEnd);
      setLoading(null);
    },
    `${guildId}-${channelId}`,
    [guildId, channelId, navigate, location],
  );
  useEffect(() => {
    const onChannelMessageCreated = (event: CustomEvent<ChannelMessageCreatedEvent>) => {
      if (event.detail.channel_id !== channelId) {
        return;
      }
      setMessages((messages) => {
        const newMessages = [
          ...messages,
          {
            id: event.detail.message_id,
            user_id: event.detail.user_id,
            user_name: event.detail.user_name,
            content: event.detail.content,
            created_at: event.detail.timestamp,
            updated_at: event.detail.timestamp,
            deleted: false,
          },
        ];
        setIsBegin((isBegin) => isBegin && newMessages.length <= 100);
        return newMessages.slice(-100);
      });
    };
    const onChannelMessageDeleted = (event: CustomEvent<ChannelMessageDeletedEvent>) => {
      if (event.detail.channel_id !== channelId) {
        return;
      }
      setMessages((messages) => {
        return messages.map((message) => {
          if (message.id === event.detail.message_id) {
            return { ...message, deleted: true };
          }
          return message;
        });
      });
    };
    if (isEnd) {
      connector.on("channel-message-created", onChannelMessageCreated);
    }
    connector.on("channel-message-deleted", onChannelMessageDeleted);
    return () => {
      connector.off("channel-message-created", onChannelMessageCreated);
      connector.off("channel-message-deleted", onChannelMessageDeleted);
    };
  }, [connector, isEnd, channelId]);
  const onLoadTop = () => {
    if (!messages.length || isBegin) {
      return;
    }
    setLoading("top");
    (async () => {
      await new Promise((resolve) => setTimeout(resolve, 3000));
      const data = await connector.request(
        "channel-message-list",
        {
          guild_id: guildId,
          channel_id: channelId,
          cursor: { direction: "prev", id: messages[0].id },
        },
        MessageListResult,
      );
      if (!data.success) {
        throw new Error(`${data.code}: ${data.message}`);
      }
      const newMessages = [...data.data.messages, ...messages];
      setMessages(newMessages.slice(0, 100));
      setIsBegin(!data.data.has_more);
      setIsEnd(isEnd && newMessages.length <= 100);
      setLoading(null);
    })();
  };
  const onLoadBottom = () => {
    if (!messages.length || isEnd) {
      return;
    }
    setLoading("bottom");
    (async () => {
      const data = await connector.request(
        "channel-message-list",
        {
          guild_id: guildId,
          channel_id: channelId,
          cursor: { direction: "next", id: messages[messages.length - 1].id },
        },
        MessageListResult,
      );
      if (!data.success) {
        throw new Error(`${data.code}: ${data.message}`);
      }
      const newMessages = [...messages, ...data.data.messages];
      setMessages(newMessages.slice(-100));
      setIsBegin(isBegin && newMessages.length <= 100);
      setIsEnd(!data.data.has_more);
      setLoading(null);
    })();
  };
  const [disabled, setDisabled] = useState(false);
  const editorRef = useRef<ChatEditRef>(null);
  const sendMessage = () => {
    if (currentMember === null || editorRef.current === null) {
      return;
    }
    const editor = editorRef.current;
    setDisabled(true);
    (async () => {
      let content = await prepareMessage(connector, editor.getContent());
      if (quoteIdRef.current !== 0) {
        content = `<quote id="${quoteIdRef.current}" />${content}`;
      }
      const data = await connector.request("channel-message-create", {
        guild_id: guildId,
        channel_id: channelId,
        user_id: currentMember.id,
        content,
      });
      if (data.success) {
        quoteIdRef.current = 0;
        editor.clear();
        setQuoteContent(null);
      }
      setDisabled(false);
    })();
  };
  const members = useContext(Members);
  const channels = useContext(Channels);
  const [currentMember, setCurrentMember] = useState<Member | null>(
    members.sortedByName[0] ?? null,
  );
  const quoteIdRef = useRef(0);
  const [quoteContent, setQuoteContent] = useState<string | null>(null);
  const onRemoveQuote = () => {
    quoteIdRef.current = 0;
    setQuoteContent(null);
  };
  const [contextMenuOpen, setContextMenuOpen] = useState(false);
  const [contextMenuPosition, setContextMenuPosition] = useState(DEFAULT_CONTEXT_MENU_POSITION);
  const contextMenuIdRef = useRef(0);
  const openContextMenu = (event: PointerEvent<HTMLDivElement>, id: number) => {
    event.preventDefault();
    setContextMenuOpen(true);
    setContextMenuPosition({ x: event.clientX, y: event.clientY });
    contextMenuIdRef.current = id;
  };
  const onQuote = () => {
    setContextMenuOpen(false);
    quoteIdRef.current = contextMenuIdRef.current;
    setQuoteContent(preview(messages.find((x) => x.id === quoteIdRef.current)?.content ?? ""));
  };
  const onEdit = () => {
    setContextMenuOpen(false);
    alert("暂未实现");
  };
  const onDelete = () => {
    setContextMenuOpen(false);
    if (currentMember === null) {
      return;
    }
    connector.request("channel-message-delete", {
      guild_id: guildId,
      channel_id: channelId,
      operator_id: currentMember.id,
      message_id: contextMenuIdRef.current,
    });
  };
  const onReact = (_reaction: string) => {
    setContextMenuOpen(false);
    alert("暂未实现");
  };
  const onContextMenuClose = () => setContextMenuOpen(false);
  return (
    <>
      <ChatScroll
        spinner={<CircularProgress sx={{ display: "block", mx: "auto", my: 0.5 }} />}
        loading={loading}
        onLoadTop={onLoadTop}
        onLoadBottom={onLoadBottom}
        stayAtBottom={isEnd}
        sx={{ flex: 1, py: 0.5 }}
      >
        {messages.map((item, index, array) => {
          const prevItem = array[index - 1];
          const nextItem = array[index + 1];
          const showSender = !prevItem || prevItem.user_id !== item.user_id;
          const showTimestamp = !nextItem || nextItem.user_id !== item.user_id;
          return (
            <ChannelMessageDisplay
              key={item.id}
              message={item}
              showSender={showSender}
              showTimestamp={showTimestamp}
              onContextMenu={(event) => openContextMenu(event, item.id)}
            />
          );
        })}
      </ChatScroll>
      <Divider />
      <ChatEdit
        ref={editorRef}
        disabled={disabled}
        direct={false}
        channels={channels}
        members={members}
        currentMember={currentMember}
        onChooseMember={setCurrentMember}
        onSendMessage={sendMessage}
        quoteContent={quoteContent}
        onRemoveQuote={onRemoveQuote}
      />
      <ChatContextMenu
        open={contextMenuOpen}
        x={contextMenuPosition.x}
        y={contextMenuPosition.y}
        onQuote={onQuote}
        onEdit={onEdit}
        onDelete={onDelete}
        onReact={onReact}
        onClose={onContextMenuClose}
      />
    </>
  );
}
