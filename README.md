# sandbox-satori

Satori 协议的沙盒协议端，支持私聊和群聊。

## 用法

先构建后端和前端，再启动，后端默认会自动将 frontend/dist 目录下的前端文件挂载到根目录下。

```bash
cd frontend
pnpm build
cd ..
cargo build
./sandbox-satori
```

## 配置

配置文件位于 config.toml

```toml
bind = "127.0.0.1:5140"
# 要监听的地址，默认为 127.0.0.1:5140

path = "/satori"
# Satori 服务的路径，默认为根目录（WebUI 路径不可修改）

token = "123456"
# Satori 及 WebUI 使用的鉴权令牌，空字符串为禁用，默认为空

frontend_path = "frontend/dist"
# 前端文件所在目录，空字符串为禁用，默认为 frontend/dist

body_size_limit = 10485760
# 请求体尺寸限制，单位为字节。若不能通过 data URI 发送或上传文件，尝试增大数值。
```

## 支持情况

### 事件

- [x] channel-added
- [ ] channel-updated
- [ ] channel-removed
- [ ] guild-emoji-added
- [ ] guild-emoji-updated
- [ ] guild-emoji-deleted
- [ ] friend-request
- [x] guild-added
- [ ] guild-updated
- [ ] guild-removed
- [ ] guild-request
- [x] guild-member-added
- [ ] guild-member-updated
- [x] guild-member-removed
- [ ] guild-member-request
- [ ] guild-role-created
- [ ] guild-role-updated
- [ ] guild-role-deleted
- [ ] interaction/button
- [x] interaction/command
- [ ] login-added
- [ ] login-removed
- [ ] login-updated
- [x] message-created
- [ ] message-updated
- [x] message-deleted
- [ ] reaction-added
- [ ] reaction-removed

### API

- [ ] channel.get
- [ ] channel.list
- [ ] channel.create
- [ ] channel.update
- [ ] channel.delete
- [ ] channel.mute
- [ ] friend.list
- [ ] friend.delete
- [ ] friend.approve
- [ ] guild.get
- [ ] guild.list
- [ ] guild.approve
- [ ] guild.member.get
- [ ] guild.member.list
- [ ] guild.member.kick
- [ ] guild.member.mute
- [ ] guild.member.approve
- [ ] guild.member.role.set
- [ ] guild.member.role.unset
- [ ] guild.role.list
- [ ] guild.role.create
- [ ] guild.role.update
- [ ] guild.role.delete
- [x] login.get
- [x] message.create
- [ ] message.get
- [x] message.delete
- [ ] message.update
- [ ] message.list
- [ ] reaction.create
- [ ] reaction.delete
- [ ] reaction.clear
- [ ] reaction.list
- [x] user.channel.create
- [x] user.get

### 消息元素

- [x] at
- [x] sharp
- [ ] emoji
- [x] a
- [x] img
- [x] audio
- [x] video
- [x] file
- [x] b / strong
- [x] i / em
- [x] u / ins
- [x] s / del
- [x] spl
- [x] code
- [x] sup
- [x] sub
- [x] br
- [x] p
- [x] message（仅用于分割多条消息，不支持合并转发）
- [x] quote
- [x] author
- [ ] button
