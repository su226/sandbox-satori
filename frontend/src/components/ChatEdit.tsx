import { computePosition, flip, shift } from "@floating-ui/dom";
import {
  Attachment,
  Block,
  Close,
  MusicNote,
  Person,
  Send,
  TextSnippet,
  Theaters,
} from "@mui/icons-material";
import {
  Avatar,
  Box,
  Chip,
  Dialog,
  DialogTitle,
  IconButton,
  List,
  ListItem,
  ListItemButton,
  ListItemIcon,
  ListItemText,
  MenuItem,
  MenuList,
  Paper,
  Snackbar,
  Tooltip,
  type Theme,
} from "@mui/material";
import Bold from "@tiptap/extension-bold";
import Code from "@tiptap/extension-code";
import Document from "@tiptap/extension-document";
import Italic from "@tiptap/extension-italic";
import Link from "@tiptap/extension-link";
import Mention, { type MentionNodeAttrs } from "@tiptap/extension-mention";
import Paragraph from "@tiptap/extension-paragraph";
import Strike from "@tiptap/extension-strike";
import Subscript from "@tiptap/extension-subscript";
import Superscript from "@tiptap/extension-superscript";
import Text from "@tiptap/extension-text";
import Underline from "@tiptap/extension-underline";
import FileHandler from "@tiptap/extension-file-handler";
import { Dropcursor, Gapcursor, UndoRedo } from "@tiptap/extensions";
import {
  Editor,
  Extension,
  Mark,
  Node,
  NodeViewWrapper,
  posToDOMRect,
  ReactNodeViewRenderer,
  ReactRenderer,
  useEditor,
  type AnyExtension,
  type NodeType,
  type ReactNodeViewProps,
  type TextType,
} from "@tiptap/react";
import {
  type SuggestionKeyDownProps,
  type SuggestionOptions,
  type SuggestionProps,
} from "@tiptap/suggestion";
import { RichTextEditorProvider, RichTextField } from "mui-tiptap";
import {
  forwardRef,
  useCallback,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type ChangeEvent,
} from "react";
import type { Channel, Member } from "../types";
import Image from "@tiptap/extension-image";
import { EMPTY_STORE, type Store } from "../contexts";

const updatePosition = (editor: Editor, element: HTMLElement) => {
  const virtualElement = {
    getBoundingClientRect: () =>
      posToDOMRect(editor.view, editor.state.selection.from, editor.state.selection.to),
  };

  computePosition(virtualElement, element, {
    placement: "bottom-start",
    strategy: "absolute",
    middleware: [shift(), flip()],
  }).then(({ x, y, strategy }) => {
    element.style.width = "max-content";
    element.style.position = strategy;
    element.style.left = `${x}px`;
    element.style.top = `${y}px`;
  });
};

interface SuggestionListRef {
  onKeyDown(props: SuggestionKeyDownProps): boolean;
}

const MentionList = forwardRef<
  SuggestionListRef,
  SuggestionProps<MentionNodeAttrs, MentionNodeAttrs>
>(function MentionList(props, ref) {
  const [selectedIndex, setSelectedIndex] = useState(0);
  const selectItem = (index: number) => {
    const item = props.items[index];
    if (item) {
      props.command(item);
    }
  };
  const upHandler = () => {
    setSelectedIndex((selectedIndex - 1 + props.items.length) % props.items.length);
  };
  const downHandler = () => {
    setSelectedIndex((selectedIndex + 1) % props.items.length);
  };
  const enterHandler = () => {
    selectItem(selectedIndex);
  };
  useEffect(() => setSelectedIndex(0), [props.items]);
  useImperativeHandle(ref, () => ({
    onKeyDown({ event }) {
      if (event.key === "ArrowUp") {
        upHandler();
        return true;
      }
      if (event.key === "ArrowDown") {
        downHandler();
        return true;
      }
      if (event.key === "Enter") {
        enterHandler();
        return true;
      }
      return false;
    },
  }));
  return (
    <Paper>
      <MenuList>
        {props.items.length ? (
          props.items.map((item, index) => (
            <MenuItem
              key={index}
              onClick={() => selectItem(index)}
              selected={index === selectedIndex}
            >
              {item.label}
            </MenuItem>
          ))
        ) : (
          <MenuItem>No result</MenuItem>
        )}
      </MenuList>
    </Paper>
  );
});

interface ModEnterOptions {
  action?(): void;
}

const ModEnter = Extension.create<ModEnterOptions>({
  name: "modEnterExtension",
  addKeyboardShortcuts() {
    return {
      "Mod-Enter": () => {
        const action = this.options.action;
        if (action) {
          action();
          return true;
        }
        return false;
      },
    };
  },
});

const Spoiler = Mark.create({
  name: "spoiler",
  parseHTML() {
    return [
      {
        tag: "span",
        attrs: { class: this.name },
      },
    ];
  },
  renderHTML() {
    return ["span", { class: this.name }, 0];
  },
  addKeyboardShortcuts() {
    return {
      "Mod-Shift-p": () => this.editor.commands.toggleMark(this.name),
    };
  },
});

const FileChip = Node.create({
  name: "file-chip",
  group: "block",
  addAttributes() {
    return {
      type: { default: "file" },
      src: { default: "" },
      name: { default: "" },
    };
  },
  parseHTML() {
    return [
      {
        tag: this.name,
        getAttrs(node) {
          return {
            type: node.dataset.type,
            name: node.dataset.name,
            src: node.dataset.src,
          };
        },
      },
    ];
  },
  renderHTML({ node }) {
    return [
      this.name,
      {
        "data-type": node.attrs.type,
        "data-name": node.attrs.name,
        "data-src": node.attrs.src,
      },
    ];
  },
  addNodeView() {
    return ReactNodeViewRenderer(function FileChipDisplay(
      props: ReactNodeViewProps<HTMLLabelElement>,
    ) {
      let icon = <TextSnippet />;
      if (props.node.attrs.type === "video") {
        icon = <Theaters />;
      } else if (props.node.attrs.type === "audio") {
        icon = <MusicNote />;
      }
      return (
        <NodeViewWrapper>
          <Chip
            icon={icon}
            label={props.node.attrs.name}
            sx={(theme) => ({
              ".ProseMirror-selectednode &": {
                outline: `3px solid ${theme.palette.primary.main}`,
              },
            })}
          />
        </NodeViewWrapper>
      );
    });
  },
});

type SuggestionInit = Omit<SuggestionOptions<MentionNodeAttrs, MentionNodeAttrs>, "editor">;

function createSuggestion(char: string, items: MentionNodeAttrs[]): SuggestionInit {
  return {
    char: char,
    items({ query }) {
      const lowerQuery = query.toLowerCase();
      return items.filter((x) => x.label?.toLowerCase().includes(lowerQuery));
    },
    render() {
      let component: ReactRenderer<SuggestionListRef>;
      return {
        onStart(props) {
          component = new ReactRenderer(MentionList, {
            props,
            editor: props.editor,
          });
          if (!props.clientRect) {
            return;
          }
          component.element.style.position = "absolute";
          document.body.appendChild(component.element);
          updatePosition(props.editor, component.element);
        },
        onUpdate(props) {
          component.updateProps(props);
          if (!props.clientRect) {
            return;
          }
          updatePosition(props.editor, component.element);
        },
        onKeyDown(props) {
          if (props.event.key === "Escape") {
            component.destroy();
            return true;
          }
          return component.ref?.onKeyDown(props) ?? false;
        },
        onExit() {
          component.destroy();
        },
      };
    },
  };
}

function useExtensions(
  direct: boolean,
  channels: Store<Channel>,
  members: Store<Member>,
  onModEnter: () => void,
) {
  const extensions = useMemo(() => {
    const extensions = [
      Document,
      Paragraph,
      Text,
      UndoRedo,
      Bold,
      Italic,
      Underline,
      Strike,
      Spoiler,
      Code,
      Superscript,
      Subscript,
      Link,
      Image,
      FileChip,
      ModEnter.configure({ action: onModEnter }),
      Dropcursor,
      Gapcursor,
      FileHandler.configure({
        onDrop: (editor, files, pos) => {
          files.forEach((file) => {
            const src = URL.createObjectURL(file);
            if (file.type.startsWith("image/")) {
              editor
                .chain()
                .insertContentAt(pos, {
                  type: "image",
                  attrs: { src },
                })
                .focus()
                .run();
            } else if (file.type.startsWith("audio/")) {
              editor
                .chain()
                .insertContentAt(pos, {
                  type: "file-chip",
                  attrs: { type: "audio", name: file.name, src },
                })
                .focus()
                .run();
            } else if (file.type.startsWith("video/")) {
              editor
                .chain()
                .insertContentAt(pos, {
                  type: "file-chip",
                  attrs: { type: "video", name: file.name, src },
                })
                .focus()
                .run();
            } else {
              editor
                .chain()
                .insertContentAt(pos, {
                  type: "file-chip",
                  attrs: { type: "file", name: file.name, src },
                })
                .focus()
                .run();
            }
          });
        },
      }),
    ];
    if (!direct) {
      const mappedMembers = [{ id: "0", label: "机器人" }].concat(
        members.sortedByName.map((x) => ({
          id: x.id.toString(),
          label: x.name,
        })),
      );
      const mappedChannels = channels.sortedByName.map((x) => ({
        id: x.id.toString(),
        label: x.name,
      }));
      extensions.push(
        Mention.configure({
          suggestions: [
            createSuggestion("@", mappedMembers),
            createSuggestion("#", mappedChannels),
          ],
        }),
      );
    }
    return extensions;
  }, [direct, channels, members, onModEnter]);
  return extensions;
}

interface Prev<T> {
  value: T;
  preventChangeBefore: number;
}

function useKeepingEditor(extensions: AnyExtension[]): [Editor, () => void] {
  const prevContent = useRef<Prev<string>>({ value: "", preventChangeBefore: 0 });
  const prevFocus = useRef<Prev<boolean>>({ value: false, preventChangeBefore: 0 });
  const editor = useEditor({ extensions }, [extensions]);
  useEffect(() => {
    editor.once("create", () => {
      editor.commands.setContent(prevContent.current.value);
      if (prevFocus.current) {
        editor.commands.focus();
      }
    });
    editor.once("unmount", () => {
      if (Date.now() > prevContent.current.preventChangeBefore) {
        prevContent.current.value = editor.getHTML();
        prevContent.current.preventChangeBefore = Date.now() + 100;
      }
      if (Date.now() > prevFocus.current.preventChangeBefore) {
        prevFocus.current.value = editor.isFocused;
        prevFocus.current.preventChangeBefore = Date.now() + 100;
      }
    });
  }, [editor]);
  const clearContent = () => {
    if (editor.isInitialized) {
      editor.commands.clearContent();
    }
    prevContent.current.value = "";
    prevContent.current.preventChangeBefore = Date.now() + 100;
  };
  return [editor, clearContent];
}

export interface ChatEditRef {
  clear(): void;
  getContent(): (NodeType | TextType)[];
}

export interface ChatEditBaseProps {
  disabled: boolean;
  quoteContent: string | null;
  onSendMessage: () => void;
  onRemoveQuote: () => void;
}

export interface ChatEditDirectProps {
  direct: true;
}

export interface ChatEditGuildProps {
  direct: false;
  channels: Store<Channel>;
  members: Store<Member>;
  currentMember: Member | null;
  onChooseMember: (member: Member) => void;
}

export type ChatEditProps = ChatEditBaseProps & (ChatEditDirectProps | ChatEditGuildProps);

export default forwardRef<ChatEditRef, ChatEditProps>(function ChatEdit(props, ref) {
  const attachmentSelectorRef = useRef<HTMLInputElement>(null);
  const addAttachment = (event: ChangeEvent<HTMLInputElement>) => {
    if (event.currentTarget.files) {
      const file = event.currentTarget.files[0];
      const src = URL.createObjectURL(file);
      if (file.type.startsWith("image/")) {
        editor.commands.setImage({ src });
      } else if (file.type.startsWith("audio/")) {
        editor.commands.insertContent({
          type: "file-chip",
          attrs: { type: "audio", name: file.name, src },
        });
      } else if (file.type.startsWith("video/")) {
        editor.commands.insertContent({
          type: "file-chip",
          attrs: { type: "video", name: file.name, src },
        });
      } else {
        editor.commands.insertContent({
          type: "file-chip",
          attrs: { type: "file", name: file.name, src },
        });
      }
    }
  };
  const [showChooseMember, setShowChooseMember] = useState(false);
  const [showSnackbar, setShowSnackbar] = useState(false);
  const memberChoosed = (member: Member) => {
    if ("onChooseMember" in props) {
      props.onChooseMember(member);
    }
    setShowChooseMember(false);
  };
  const currentMember = props.direct ? null : props.currentMember;
  const onSendMessage = props.onSendMessage;
  const sendMessage = useCallback(() => {
    if (!props.direct && currentMember === null) {
      setShowSnackbar(true);
      return;
    }
    onSendMessage();
  }, [props.direct, currentMember, onSendMessage, setShowSnackbar]);
  const channels = props.direct ? EMPTY_STORE : props.channels;
  const members = props.direct ? EMPTY_STORE : props.members;
  const extensions = useExtensions(props.direct, channels, members, sendMessage);
  const [editor, clearContent] = useKeepingEditor(extensions);
  useImperativeHandle(
    ref,
    () => ({
      clear() {
        clearContent();
      },
      getContent() {
        return editor.getJSON().content ?? [];
      },
    }),
    [editor, clearContent],
  );
  return (
    <Box sx={{ display: "flex", alignItems: "flex-end" }}>
      <input
        type="file"
        style={{ display: "none" }}
        onChange={addAttachment}
        ref={attachmentSelectorRef}
      />
      <Tooltip title="附件">
        <IconButton
          onClick={() => attachmentSelectorRef.current?.click()}
          disabled={props.disabled}
        >
          <Attachment />
        </IconButton>
      </Tooltip>
      {!props.direct && (
        <Tooltip title={props.currentMember === null ? "未选择成员" : props.currentMember.name}>
          <IconButton sx={{ p: 0 }} onClick={() => setShowChooseMember(true)}>
            <Avatar>{props.currentMember ? props.currentMember.name[0] : <Block />}</Avatar>
          </IconButton>
        </Tooltip>
      )}
      <Box sx={{ flex: 1, alignSelf: "stretch", display: "flex", flexDirection: "column" }}>
        {props.quoteContent !== null && (
          <Box
            sx={(theme) => ({
              mt: 1,
              display: "flex",
              alignItems: "center",
              backgroundColor:
                theme.palette.mode === "dark" ? "rgba(255,255,255,0.1)" : "rgba(0,0,0,0.1)",
              borderLeftWidth: 3,
              borderLeftStyle: "solid",
              borderLeftColor:
                theme.palette.mode === "dark" ? "rgba(255,255,255,0.1)" : "rgba(0,0,0,0.1)",
              borderRadius: 1,
            })}
          >
            <Box
              sx={{
                flex: 1,
                px: 1,
                py: 0.5,
                width: 0,
                overflow: "hidden",
                whiteSpace: "nowrap",
                textOverflow: "ellipsis",
              }}
            >
              {props.quoteContent}
            </Box>
            <IconButton sx={{ ml: "auto" }} size="small" onClick={props.onRemoveQuote}>
              <Close />
            </IconButton>
          </Box>
        )}
        <RichTextEditorProvider editor={editor}>
          <RichTextField
            variant="standard"
            disabled={props.disabled}
            sx={(theme: Theme) => ({
              "& .MuiTiptap-RichTextContent-root": { p: 1 },
              "& .ProseMirror": {
                "& img:not(.ProseMirror-separator)": { maxWidth: 100, maxHeight: 100 },
                "& .spoiler": {
                  backgroundColor: theme.palette.mode === "dark" ? "white" : "black",
                  color: theme.palette.mode === "dark" ? "black" : "white",
                },
              },
            })}
          />
        </RichTextEditorProvider>
      </Box>
      <Tooltip title="发送">
        <IconButton onClick={sendMessage} disabled={props.disabled}>
          <Send />
        </IconButton>
      </Tooltip>
      <Dialog open={showChooseMember} onClose={() => setShowChooseMember(false)}>
        <DialogTitle>选择成员</DialogTitle>
        <List sx={{ py: 0 }}>
          {members.sortedByName.map((member) => (
            <ListItem disablePadding key={member.id}>
              <ListItemButton onClick={() => memberChoosed(member)}>
                <ListItemIcon>
                  <Person />
                </ListItemIcon>
                <ListItemText primary={member.name} />
              </ListItemButton>
            </ListItem>
          ))}
        </List>
      </Dialog>
      <Snackbar
        open={showSnackbar}
        autoHideDuration={6000}
        onClose={() => setShowSnackbar(false)}
        message="请先选择成员"
        anchorOrigin={{ horizontal: "right", vertical: "bottom" }}
      />
    </Box>
  );
});
