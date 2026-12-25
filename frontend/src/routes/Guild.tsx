import { Add, Delete } from "@mui/icons-material";
import {
  Box,
  Button,
  Dialog,
  DialogActions,
  DialogContent,
  DialogTitle,
  Divider,
  IconButton,
  Tab,
  Tabs,
  TextField,
  Tooltip,
} from "@mui/material";
import { useEffect, useState } from "react";
import { Link, Outlet, useNavigate, useParams } from "react-router";
import z from "zod";
import {
  Channels,
  createStore,
  Members,
  useConnector,
  useFullFetch,
  type Store,
} from "../contexts";
import type { ChannelCreatedEvent, MemberAddedEvent, MemberRemovedEvent } from "../events";
import { Member } from "../types";

const Channel = z.object({
  id: z.int(),
  name: z.string(),
});
type Channel = z.infer<typeof Channel>;

const ChannelList = z.array(Channel);
const MemberList = z.array(Member);

export default function Guild() {
  const params = useParams();
  const guildId = parseInt(params.guild!);
  const channelId = params.channel === undefined ? null : parseInt(params.channel);
  const [channels, setChannels] = useState<Store<Channel>>(createStore());
  const [members, setMembers] = useState<Store<Member>>(createStore());
  const connector = useConnector();
  const navigate = useNavigate();
  useFullFetch(
    (connector) => connector.request("channel-list", { guild_id: guildId }, ChannelList),
    (data) => {
      if (!data.success) {
        if (data.code === "GUILD_NOT_FOUND") {
          navigate(`/app`);
          return;
        } else {
          throw new Error(`${data.code}: ${data.message}`);
        }
      }
      setChannels(
        createStore(
          data.data.toSorted((a, b) => a.name.localeCompare(b.name)),
          Object.fromEntries(data.data.map((x) => [x.id, x])),
        ),
      );
    },
    guildId,
    [guildId, navigate],
  );
  useFullFetch(
    (connector) => connector.request("member-list", { guild_id: guildId }, MemberList),
    (data) => {
      if (!data.success) {
        if (data.code === "GUILD_NOT_FOUND") {
          navigate(`/app`);
          return;
        } else {
          throw new Error(`${data.code}: ${data.message}`);
        }
      }
      setMembers(
        createStore(
          data.data.toSorted((a, b) => a.name.localeCompare(b.name)),
          Object.fromEntries(data.data.map((x) => [x.id, x])),
        ),
      );
    },
    guildId,
    [guildId, navigate],
  );
  useEffect(() => {
    const onChannelCreated = (event: CustomEvent<ChannelCreatedEvent>) => {
      if (event.detail.guild_id === guildId) {
        setChannels((channels) => {
          const newChannels = [
            ...channels.sortedByName,
            {
              id: event.detail.channel_id,
              name: event.detail.name,
            },
          ];
          return createStore(
            newChannels.toSorted((a, b) => a.name.localeCompare(b.name)),
            Object.fromEntries(newChannels.map((x) => [x.id, x])),
          );
        });
      }
    };
    const onMemberAdded = (event: CustomEvent<MemberAddedEvent>) => {
      if (event.detail.guild_id === guildId) {
        setMembers((members) => {
          const newMembers = [
            ...members.sortedByName,
            {
              id: event.detail.user_id,
              name: event.detail.name,
            },
          ];
          return createStore(
            newMembers.toSorted((a, b) => a.name.localeCompare(b.name)),
            Object.fromEntries(newMembers.map((x) => [x.id, x])),
          );
        });
      }
    };
    const onMemberRemoved = (event: CustomEvent<MemberRemovedEvent>) => {
      if (event.detail.guild_id === guildId) {
        setMembers((members) => {
          const newMembers = members.sortedByName.filter((x) => x.id !== event.detail.user_id);
          return createStore(newMembers, Object.fromEntries(newMembers.map((x) => [x.id, x])));
        });
      }
    };
    connector.on("channel-created", onChannelCreated);
    connector.on("member-added", onMemberAdded);
    connector.on("member-removed", onMemberRemoved);
    return () => {
      connector.off("channel-created", onChannelCreated);
      connector.off("member-added", onMemberAdded);
      connector.off("member-removed", onMemberRemoved);
    };
  }, [connector, guildId]);
  const [showAddChannel, setShowAddChannel] = useState(false);
  const addChannel = (event: React.SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const data = new FormData(event.target);
    const name = data.get("name")!.toString();
    setShowAddChannel(false);
    connector.request("channel-create", {
      guild_id: guildId,
      name,
    });
  };
  const deleteChannel = () => {
    alert("暂未实现");
  };
  return (
    <>
      <Box sx={{ display: "flex", alignItems: "center", gap: 0.5, mr: 0.5 }}>
        <Tabs sx={{ flex: 1 }} value={channelId === null ? "members" : channelId}>
          <Tab value="members" label="成员" to={`/app/guild/${params.guild}`} component={Link} />
          {channels.sortedByName.map((channel) => (
            <Tab
              key={channel.id}
              value={channel.id}
              label={channel.name}
              to={`/app/guild/${params.guild}/channel/${channel.id}`}
              component={Link}
            />
          ))}
        </Tabs>
        <Tooltip title="添加频道">
          <IconButton onClick={() => setShowAddChannel(true)}>
            <Add />
          </IconButton>
        </Tooltip>
        <Tooltip title={channelId === null ? "请先选择要删除的频道" : "删除频道"}>
          <IconButton disabled={channelId === null} onClick={deleteChannel}>
            <Delete />
          </IconButton>
        </Tooltip>
      </Box>
      <Divider />
      <Channels.Provider value={channels}>
        <Members.Provider value={members}>
          <Outlet />
        </Members.Provider>
      </Channels.Provider>
      <Dialog open={showAddChannel} onClose={() => setShowAddChannel(false)}>
        <DialogTitle>添加频道</DialogTitle>
        <DialogContent>
          <form onSubmit={addChannel} id="add-channel-form">
            <TextField autoFocus required margin="dense" name="name" label="名称" fullWidth />
          </form>
        </DialogContent>
        <DialogActions>
          <Button onClick={() => setShowAddChannel(false)}>取消</Button>
          <Button type="submit" form="add-channel-form">
            新建
          </Button>
        </DialogActions>
      </Dialog>
    </>
  );
}
