import { Delete, Person, PersonAdd } from "@mui/icons-material";
import {
  Button,
  Dialog,
  DialogActions,
  DialogTitle,
  IconButton,
  List,
  ListItem,
  ListItemButton,
  ListItemIcon,
  ListItemText,
  Tooltip,
} from "@mui/material";
import { useContext, useState } from "react";
import { useParams } from "react-router";
import { Members, useConnector, Users } from "../contexts";

export default function GuildMembers() {
  const params = useParams();
  const guildId = parseInt(params.guild!);
  const members = useContext(Members);
  const [showAddMember, setShowAddMember] = useState(false);
  const users = useContext(Users);
  const connector = useConnector();
  const addMember = (id: number) => {
    setShowAddMember(false);
    connector.request("member-add", {
      guild_id: guildId,
      user_id: id,
    });
  };
  const removeMember = (id: number) => {
    connector.request("member-remove", {
      guild_id: guildId,
      user_id: id,
    });
  };
  return (
    <>
      <List sx={{ overflowY: "auto" }}>
        {members.sortedByName.map((member) => (
          <ListItem
            key={member.id}
            secondaryAction={
              <Tooltip title="移除成员">
                <IconButton onClick={() => removeMember(member.id)} edge="end">
                  <Delete />
                </IconButton>
              </Tooltip>
            }
          >
            <ListItemIcon>
              <Person />
            </ListItemIcon>
            <ListItemText primary={member.name} />
          </ListItem>
        ))}
        <ListItem disablePadding>
          <ListItemButton onClick={() => setShowAddMember(true)}>
            <ListItemIcon>
              <PersonAdd />
            </ListItemIcon>
            <ListItemText primary="添加成员" />
          </ListItemButton>
        </ListItem>
      </List>
      <Dialog open={showAddMember} onClose={() => setShowAddMember(false)}>
        <DialogTitle>添加成员</DialogTitle>
        <List sx={{ py: 0 }}>
          {users.sortedByName.map((dialog) => (
            <ListItem disablePadding key={dialog.id}>
              <ListItemButton onClick={() => addMember(dialog.id)}>
                <ListItemIcon>
                  <Person />
                </ListItemIcon>
                <ListItemText primary={dialog.name} />
              </ListItemButton>
            </ListItem>
          ))}
        </List>
        <DialogActions>
          <Button onClick={() => setShowAddMember(false)}>取消</Button>
        </DialogActions>
      </Dialog>
    </>
  );
}
