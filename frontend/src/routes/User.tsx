import { Avatar, CircularProgress, Divider } from "@mui/material";
import { useContext, useEffect, useRef, useState, type PointerEvent } from "react";
import z from "zod";
import ChatScroll from "../components/ChatScroll";
import ChatEdit, { type ChatEditRef } from "../components/ChatEdit";
import { useNavigate, useParams } from "react-router";
import { useConnector, useFullFetch, Users } from "../contexts";
import type { UserMessageCreatedEvent } from "../events";
import MessageDisplay from "../components/MessageDisplay";
import { SmartToy } from "@mui/icons-material";
import { prepareMessage } from "../send";
import { DEFAULT_CONTEXT_MENU_POSITION } from "../types";
import ChatContextMenu from "../components/ChatContextMenu";
import { preview } from "../satori_elements";

const UserMessage = z.object({
  id: z.int(),
  outgoing: z.boolean(),
  content: z.string(),
  created_at: z.iso.datetime(),
  updated_at: z.iso.datetime(),
  deleted: z.boolean(),
});
type UserMessage = z.infer<typeof UserMessage>;

const MessageListResult = z.object({
  messages: z.array(UserMessage),
  has_more: z.boolean(),
});

interface UserMessageDisplayProps {
  message: UserMessage;
  showSender: boolean;
  showTimestamp: boolean;
  userName: string;
  onContextMenu: (event: PointerEvent<HTMLDivElement>) => void;
}

function UserMessageDisplay(props: UserMessageDisplayProps) {
  const sender = props.showSender
    ? props.message.outgoing
      ? {
          name: "机器人",
          avatar: (
            <Avatar>
              <SmartToy />
            </Avatar>
          ),
        }
      : {
          name: props.userName,
          avatar: <Avatar>{props.userName[0]}</Avatar>,
        }
    : null;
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

export default function User() {
  const params = useParams();
  const userId = parseInt(params.user!);
  const [loading, setLoading] = useState<"top" | "bottom" | null>("bottom");
  const [isBegin, setIsBegin] = useState(true);
  const [isEnd, setIsEnd] = useState(true);
  const [messages, setMessages] = useState<UserMessage[]>([]);
  const connector = useConnector();
  const navigate = useNavigate();
  useFullFetch(
    async (connector) => {
      if (isEnd) {
        const result = await connector.request(
          "user-message-list",
          { user_id: userId },
          MessageListResult,
        );
        return [result, true] as const;
      } else {
        const result = await connector.request(
          "user-message-list",
          {
            user_id: userId,
            cursor: { direction: "prev", id: messages[messages.length - 1].id + 1 },
          },
          MessageListResult,
        );
        return [result, false] as const;
      }
    },
    ([data, isEnd]) => {
      if (!data.success) {
        if (data.code === "USER_NOT_FOUND") {
          navigate("/app");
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
    userId,
    [userId, navigate],
  );
  useEffect(() => {
    const onUserMessageCreated = (event: CustomEvent<UserMessageCreatedEvent>) => {
      if (event.detail.user_id !== userId) {
        return;
      }
      setMessages((messages) => {
        const newMessages = [
          ...messages,
          {
            id: event.detail.message_id,
            outgoing: event.detail.outgoing,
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
    if (isEnd) {
      connector.on("user-message-created", onUserMessageCreated);
    }
    return () => {
      connector.off("user-message-created", onUserMessageCreated);
    };
  }, [connector, isEnd, userId]);
  const onLoadTop = () => {
    if (!messages.length || isBegin) {
      return;
    }
    setLoading("top");
    (async () => {
      const data = await connector.request(
        "user-message-list",
        {
          user_id: userId,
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
        "user-message-list",
        {
          user_id: userId,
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
    if (editorRef.current === null) {
      return;
    }
    const editor = editorRef.current;
    setDisabled(true);
    (async () => {
      let content = await prepareMessage(connector, editor.getContent());
      if (quoteIdRef.current !== 0) {
        content = `<quote id="${quoteIdRef.current}" />${content}`;
      }
      const data = await connector.request("user-message-create", {
        user_id: userId,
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
  const users = useContext(Users);
  const userName = users.byId[userId]?.name ?? "未知";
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
    connector.request("user-message-delete", {
      user_id: userId,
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
          const showSender = !prevItem || prevItem.outgoing !== item.outgoing;
          const showTimestamp = !nextItem || nextItem.outgoing !== item.outgoing;
          return (
            <UserMessageDisplay
              key={item.id}
              message={item}
              showSender={showSender}
              showTimestamp={showTimestamp}
              userName={userName}
              onContextMenu={(event) => openContextMenu(event, item.id)}
            />
          );
        })}
      </ChatScroll>
      <Divider />
      <ChatEdit
        ref={editorRef}
        disabled={disabled}
        direct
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
