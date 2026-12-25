import {
  Alert,
  Box,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Divider,
  Drawer,
  IconButton,
  List,
  ListItem,
  ListItemButton,
  ListItemIcon,
  ListItemText,
  TextField,
  Toolbar,
  Tooltip,
} from "@mui/material";
import { Delete, Group, GroupAdd, LinkOff, Person, PersonAdd } from "@mui/icons-material";
import { Link, Outlet, useNavigate, useParams } from "react-router";
import { useEffect, useMemo, useState } from "react";
import {
  ChannelMessageCreatedEvent,
  GuildCreatedEvent,
  UserCreatedEvent,
  UserMessageCreatedEvent,
} from "../events";
import { Dialogs, DialogUser, type Dialog as DialogObject } from "../types";
import { createStore, useConnector, useFullFetch, Users, type Store } from "../contexts";
import { preview } from "../satori_elements";

const drawerWidth = 240;

function MessagePreview({ dialog }: { dialog: DialogObject }) {
  const previewContent = useMemo(() => {
    if (dialog.preview === null) {
      return "无消息";
    }
    if (dialog.type === "guild") {
      return `${dialog.preview.channel_name}: ${preview(dialog.preview.message)}`;
    } else {
      return preview(dialog.preview);
    }
  }, [dialog.type, dialog.preview]);
  return (
    <Box
      sx={{
        flex: 1,
        whiteSpace: "nowrap",
        overflow: "hidden",
        textOverflow: "ellipsis",
      }}
      component="span"
    >
      {previewContent}
    </Box>
  );
}

function formatTime(timestamp: string): string {
  const date = new Date(timestamp);
  return `${date.getHours().toString().padStart(2, "0")}:${date.getMinutes().toString().padStart(2, "0")}`;
}

export default function App() {
  const params = useParams();
  const selectedDialog = params.guild
    ? -parseInt(params.guild)
    : params.user
      ? parseInt(params.user)
      : null;
  const [dialogs, setDialogs] = useState<DialogObject[]>([]);
  const [users, setUsers] = useState<Store<DialogUser>>(createStore());
  const connector = useConnector();
  const [disconnected, setDisconnected] = useState(false);
  useFullFetch(
    (connector) => connector.request("dialog-list", null, Dialogs),
    (data) => {
      if (!data.success) {
        throw new Error(`${data.code}: ${data.message}`);
      }
      setDialogs(
        data.data.toSorted(
          (a, b) => new Date(b.timestamp).valueOf() - new Date(a.timestamp).valueOf(),
        ),
      );
      const users = data.data.filter((x) => x.type === "user");
      setUsers(
        createStore(
          users.toSorted((a, b) => a.name.localeCompare(b.name)),
          Object.fromEntries(users.map((x) => [x.id, x])),
        ),
      );
    },
    "",
    [],
  );
  useEffect(() => {
    const onUserCreated = (event: CustomEvent<UserCreatedEvent>) => {
      const dialog = {
        type: "user" as const,
        id: event.detail.user_id,
        name: event.detail.name,
        preview: null,
        timestamp: event.detail.timestamp,
      };
      setDialogs((dialogs) => [dialog, ...dialogs]);
      setUsers((users) => {
        const newUsers = [dialog, ...users.sortedByName];
        return createStore(
          newUsers.toSorted((a, b) => a.name.localeCompare(b.name)),
          Object.fromEntries(newUsers.map((x) => [x.id, x])),
        );
      });
    };
    const onGuildCreated = (event: CustomEvent<GuildCreatedEvent>) => {
      setDialogs((dialogs) => [
        {
          type: "guild",
          id: event.detail.guild_id,
          name: event.detail.name,
          preview: null,
          timestamp: event.detail.timestamp,
        },
        ...dialogs,
      ]);
    };
    const onUserMessageCreated = (event: CustomEvent<UserMessageCreatedEvent>) => {
      setDialogs((dialogs) => {
        const currentDialog = dialogs
          .filter((x) => x.type === "user" && x.id === event.detail.user_id)
          .map((x) => ({
            type: "user" as const,
            id: x.id,
            name: x.name,
            preview: event.detail.content,
            timestamp: event.detail.timestamp,
          }));
        const otherDialog = dialogs.filter(
          (x) => x.type !== "user" || x.id !== event.detail.user_id,
        );
        return [...currentDialog, ...otherDialog];
      });
    };
    const onChannelMessageCreated = (event: CustomEvent<ChannelMessageCreatedEvent>) => {
      setDialogs((dialogs) => {
        const currentDialog = dialogs
          .filter((x) => x.type === "guild" && x.id === event.detail.guild_id)
          .map((x) => ({
            type: "guild" as const,
            id: x.id,
            name: x.name,
            preview: {
              channel_name: event.detail.channel_name,
              message: event.detail.content,
            },
            timestamp: event.detail.timestamp,
          }));
        const otherDialog = dialogs.filter(
          (x) => x.type !== "guild" || x.id !== event.detail.guild_id,
        );
        return [...currentDialog, ...otherDialog];
      });
    };
    const onConnect = () => setDisconnected(false);
    const onDisconnect = () => setDisconnected(true);
    connector.on("user-created", onUserCreated);
    connector.on("guild-created", onGuildCreated);
    connector.on("user-message-created", onUserMessageCreated);
    connector.on("channel-message-created", onChannelMessageCreated);
    connector.on("connect", onConnect);
    connector.on("disconnect", onDisconnect);
    return () => {
      connector.off("user-created", onUserCreated);
      connector.off("guild-created", onGuildCreated);
      connector.off("user-message-created", onUserMessageCreated);
      connector.off("channel-message-created", onChannelMessageCreated);
      connector.off("connect", onConnect);
      connector.off("disconnect", onDisconnect);
    };
  }, [connector]);
  const [showAddUser, setShowAddUser] = useState(false);
  const addUser = (event: React.SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const data = new FormData(event.target);
    const name = data.get("name")!.toString();
    setShowAddUser(false);
    connector.request("user-create", { name });
  };
  const [showAddGuild, setShowAddGuild] = useState(false);
  const addGuild = (event: React.SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const data = new FormData(event.target);
    const name = data.get("name")!.toString();
    setShowAddGuild(false);
    connector.request("guild-create", { name });
  };
  const [showDelete, setShowDelete] = useState(false);
  const navigate = useNavigate();
  const deleteDialog = () => {
    if (selectedDialog === null) {
      return;
    }
    setShowDelete(false);
    navigate("/app");
    alert("暂未实现");
    // (async () => {
    //   if (selectedDialog < 0) {
    //     await connector.request("delete-guild", { guild_id: -selectedDialog });
    //   } else {
    //     await connector.request("delete-user", { user_id: selectedDialog });
    //   }
    // })();
  };
  return (
    <Box sx={{ display: "flex" }}>
      <Drawer
        variant="permanent"
        sx={{
          width: drawerWidth,
          flexShrink: 0,
          [`& .MuiDrawer-paper`]: { width: drawerWidth, boxSizing: "border-box" },
        }}
      >
        {disconnected && (
          <Alert icon={<LinkOff />} color="error">
            连接已断开
          </Alert>
        )}
        <Toolbar sx={{ display: "flex", gap: 1 }}>
          <Tooltip title="添加用户">
            <IconButton edge="start" onClick={() => setShowAddUser(true)}>
              <PersonAdd />
            </IconButton>
          </Tooltip>
          <Tooltip title="添加群组" onClick={() => setShowAddGuild(true)}>
            <IconButton>
              <GroupAdd />
            </IconButton>
          </Tooltip>
          <Tooltip
            title={
              selectedDialog === null
                ? "请先选中要删除的对话"
                : selectedDialog < 0
                  ? "删除群组"
                  : "删除用户"
            }
          >
            <IconButton
              disabled={selectedDialog === null}
              edge="end"
              onClick={() => setShowDelete(true)}
            >
              <Delete />
            </IconButton>
          </Tooltip>
        </Toolbar>
        <Divider />
        <Box sx={{ overflowY: "auto" }}>
          <List>
            {dialogs.map((dialog) => (
              <ListItem key={dialog.type === "guild" ? -dialog.id : dialog.id} disablePadding>
                <ListItemButton
                  component={Link}
                  to={
                    dialog.type === "guild" ? `/app/guild/${dialog.id}` : `/app/user/${dialog.id}`
                  }
                  selected={(dialog.type === "guild" ? -dialog.id : dialog.id) === selectedDialog}
                >
                  <ListItemIcon>{dialog.type == "guild" ? <Group /> : <Person />}</ListItemIcon>
                  <ListItemText
                    primary={dialog.name}
                    secondary={
                      <>
                        <MessagePreview dialog={dialog} />
                        <Box component="span">{formatTime(dialog.timestamp)}</Box>
                      </>
                    }
                    sx={{
                      "& .MuiListItemText-secondary": {
                        display: "flex",
                      },
                    }}
                  />
                </ListItemButton>
              </ListItem>
            ))}
          </List>
        </Box>
      </Drawer>
      <Box
        component="main"
        sx={{
          flex: 1,
          display: "flex",
          flexDirection: "column",
          height: "100vh",
        }}
      >
        <Users.Provider value={users}>
          <Outlet />
        </Users.Provider>
      </Box>
      <Dialog open={showAddUser} onClose={() => setShowAddUser(false)}>
        <DialogTitle>添加用户</DialogTitle>
        <DialogContent>
          <form onSubmit={addUser} id="add-user-form">
            <TextField autoFocus required margin="dense" name="name" label="昵称" fullWidth />
          </form>
        </DialogContent>
        <DialogActions>
          <Button onClick={() => setShowAddUser(false)}>取消</Button>
          <Button type="submit" form="add-user-form">
            新建
          </Button>
        </DialogActions>
      </Dialog>
      <Dialog open={showAddGuild} onClose={() => setShowAddGuild(false)}>
        <DialogTitle>添加用户</DialogTitle>
        <DialogContent>
          <form onSubmit={addGuild} id="add-guild-form">
            <TextField autoFocus required margin="dense" name="name" label="名称" fullWidth />
          </form>
        </DialogContent>
        <DialogActions>
          <Button onClick={() => setShowAddGuild(false)}>取消</Button>
          <Button type="submit" form="add-guild-form">
            新建
          </Button>
        </DialogActions>
      </Dialog>
      <Dialog open={showDelete} onClose={() => setShowDelete(false)}>
        <DialogTitle>删除{selectedDialog && selectedDialog < 0 ? "群组" : "用户"}</DialogTitle>
        <DialogActions>
          <Button onClick={() => setShowDelete(false)}>取消</Button>
          <Button onClick={deleteDialog}>删除</Button>
        </DialogActions>
      </Dialog>
    </Box>
  );
}
