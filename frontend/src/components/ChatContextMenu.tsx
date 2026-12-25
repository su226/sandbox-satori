import { Box, Divider, IconButton, MenuItem, MenuList, Popover } from "@mui/material";

const REACTIONS = ["👍", "👎", "😄", "🎉", "😕", "❤️", "🚀", "👀"];

export interface ChatContextMenuProps {
  open: boolean;
  x: number;
  y: number;
  onQuote: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onReact: (reaction: string) => void;
  onClose: () => void;
}

export default function ChatContextMenu(props: ChatContextMenuProps) {
  return (
    <Popover
      open={props.open}
      anchorReference="anchorPosition"
      anchorPosition={{ left: props.x, top: props.y }}
      onClose={props.onClose}
    >
      <Box sx={{ p: 1 }}>
        {REACTIONS.map((x) => (
          <IconButton key={x} size="small" onClick={() => props.onReact(x)}>
            {x}
          </IconButton>
        ))}
      </Box>
      <Divider />
      <MenuList>
        <MenuItem onClick={props.onQuote}>回复</MenuItem>
        <MenuItem onClick={props.onEdit}>编辑</MenuItem>
        <MenuItem onClick={props.onDelete}>删除</MenuItem>
      </MenuList>
    </Popover>
  );
}
