pub const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8" />
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<title>眠川 VRC 热上传 v2.0.3</title>
<style>
:root {
  --bg: #0f1218;
  --panel: #161b24;
  --panel-2: #1d2431;
  --border: #2a3345;
  --text: #e6ebf5;
  --muted: #8b96aa;
  --accent: #38bdf8;
  --accent-strong: #0ea5e9;
  --accent-hover: #0284c7;
  --ok: #2ecc71;
  --warn: #eab308;
  --err: #ef4444;
  --radius: 6px;
  --font-ui: "Segoe UI", "Microsoft YaHei UI", "Yu Gothic UI", "Malgun Gothic", sans-serif;
  --font-mono: Consolas, "Microsoft YaHei UI", "Yu Gothic UI", "Malgun Gothic", monospace;
}
* { box-sizing: border-box; }
html, body {
  margin: 0; padding: 0; height: 100%;
  background: var(--bg); color: var(--text);
  font-family: var(--font-ui);
  font-size: 13px; overflow: hidden;
}
.app { display: flex; height: 100vh; width: 100vw; }
.sidebar {
  width: 240px; min-width: 240px; background: var(--panel);
  border-right: 1px solid var(--border);
  display: flex; flex-direction: column; padding: 12px 10px; gap: 8px;
}
.brand { padding: 4px 6px 8px; border-bottom: 1px solid var(--border); }
.brand h1 { margin: 0; font-size: 15px; font-weight: 700; }
.brand .sub { font-size: 11px; color: var(--muted); margin-top: 2px; font-family: var(--font-mono); }
.lang-bar { display: grid; grid-template-columns: repeat(4, 1fr); gap: 4px; margin-top: 8px; }
.lang-btn {
  background: transparent; color: var(--muted); border: 1px solid var(--border);
  border-radius: var(--radius); padding: 3px 0; font-size: 11px; cursor: pointer; text-align: center;
}
.lang-btn:hover { color: var(--text); border-color: var(--accent); }
.lang-btn.active { background: rgba(56,189,248,.16); border-color: var(--accent); color: #fff; font-weight: 600; }
.nav { display: flex; flex-direction: column; gap: 3px; flex: 1; overflow-y: auto; }
.nav-btn {
  display: flex; align-items: center; justify-content: space-between;
  background: transparent; color: var(--text); border: 1px solid transparent;
  border-radius: var(--radius); padding: 8px 10px; cursor: pointer; text-align: left;
  font-size: 13px; transition: .12s;
}
.nav-btn:hover { background: var(--panel-2); }
.nav-btn.active { background: rgba(56,189,248,.14); border-color: rgba(56,189,248,.4); color: #fff; font-weight: 600; }
.badge {
  background: var(--accent-strong); color: #fff; font-size: 11px;
  border-radius: 999px; padding: 1px 7px; min-width: 20px; text-align: center;
}
.badge.hidden { display: none; }
.account-card {
  background: var(--panel-2); border: 1px solid var(--border);
  border-radius: var(--radius); padding: 10px;
}
.account-title { font-size: 11px; color: var(--muted); margin-bottom: 6px; display: flex; justify-content: space-between; }
.dot { display: inline-block; width: 7px; height: 7px; border-radius: 50%; margin-right: 5px; background: var(--muted); }
.dot.on { background: var(--ok); }
.shortcuts { display: flex; gap: 6px; }
.shortcuts button { flex: 1; font-size: 11.5px; padding: 5px; }

.main { flex: 1; overflow-y: auto; padding: 16px 20px; }
.page { display: none; max-width: 1360px; margin: 0 auto; }
.page.active { display: block; }
h2 { margin: 0 0 12px; font-size: 16px; font-weight: 700; }
.card {
  background: var(--panel); border: 1px solid var(--border);
  border-radius: var(--radius); padding: 12px 14px; margin-bottom: 10px;
}
.card h3 { margin: 0 0 10px; font-size: 13.5px; font-weight: 600; }
.field { margin-bottom: 10px; }
.field label { display: block; font-size: 12px; color: var(--muted); margin-bottom: 4px; }
.row { display: flex; gap: 8px; align-items: center; }
.grid-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
input[type=text], input[type=password], textarea, select {
  width: 100%; background: var(--bg); color: var(--text);
  border: 1px solid var(--border); border-radius: var(--radius);
  padding: 7px 9px; font-size: 13px; font-family: inherit;
}
input:focus, textarea:focus, select:focus { outline: none; border-color: var(--accent); }
input:disabled { opacity: 0.45; cursor: not-allowed; }
textarea { resize: vertical; min-height: 58px; }
button {
  background: var(--panel-2); color: var(--text); border: 1px solid var(--border);
  border-radius: var(--radius); padding: 6px 11px; cursor: pointer; font-size: 12.5px;
  white-space: nowrap; transition: .12s; font-family: inherit;
}
button:hover:not(:disabled) { border-color: var(--accent); color: #fff; }
button:disabled { opacity: 0.45; cursor: not-allowed; }
button.primary { background: var(--accent-strong); border-color: var(--accent); color: #fff; font-weight: 600; }
button.primary:hover:not(:disabled) { background: var(--accent-hover); border-color: #7dd3fc; }
button.danger { background: rgba(239,68,68,.12); border-color: rgba(239,68,68,.45); color: #fca5a5; }
button.danger:hover:not(:disabled) { background: rgba(239,68,68,.26); color: #fff; }

.pill {
  display: inline-flex; align-items: center; gap: 5px;
  padding: 2px 7px; border-radius: 4px; font-size: 11px;
  background: var(--bg); border: 1px solid var(--border); color: var(--muted);
}
.pill.ok { color: var(--ok); border-color: rgba(46,204,113,.38); background: rgba(46,204,113,.08); }
.pill.warn { color: var(--warn); border-color: rgba(234,179,8,.38); background: rgba(234,179,8,.08); }
.pill.err { color: var(--err); border-color: rgba(239,68,68,.38); background: rgba(239,68,68,.08); }
.pill.run { color: var(--accent); border-color: rgba(56,189,248,.38); background: rgba(56,189,248,.1); }
.kind-dot { width: 6px; height: 6px; border-radius: 50%; display: inline-block; flex-shrink: 0; }
.kind-dot.avatar { background: var(--accent); }
.kind-dot.world { background: var(--warn); }

.progress-wrap { margin-top: 6px; }
.progress-track { height: 6px; background: var(--bg); border-radius: 3px; overflow: hidden; border: 1px solid var(--border); }
.progress-bar { height: 100%; background: var(--accent); transition: width .12s linear; }
.progress-bar.ok { background: var(--ok); }
.progress-bar.err { background: var(--err); }
.stage-line { font-size: 11.5px; color: var(--muted); margin-top: 5px; display: flex; gap: 10px; flex-wrap: wrap; }
.job-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap; }
.job-head-left { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; min-width: 0; }
.job-head-acts { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.job-stage-line { font-size: 11.5px; color: var(--accent); margin-top: 3px; }
.job-meta { font-size: 11px; color: var(--muted); margin-top: 4px; display: flex; gap: 12px; flex-wrap: wrap; }
.inline-job-bar {
  margin-top: 10px; padding: 8px 10px; border-radius: var(--radius);
  background: var(--panel-2); border: 1px solid var(--border);
  display: none; flex-direction: column; gap: 5px;
}
.inline-job-bar.show { display: flex; }
.log-box {
  background: #090b10; border: 1px solid var(--border); border-radius: var(--radius);
  padding: 10px; font-family: var(--font-mono); font-size: 11.5px;
  max-height: 220px; overflow-y: auto; white-space: pre-wrap; word-break: break-all;
  margin-top: 8px; color: #c7d2e4;
}
.list-item {
  background: var(--panel-2); border: 1px solid var(--border);
  border-radius: var(--radius); padding: 10px 12px; margin-bottom: 8px;
}
.job-layout { display: flex; gap: 10px; align-items: flex-start; }
.job-thumb {
  width: 76px; height: 57px; border-radius: 4px; object-fit: cover; flex-shrink: 0;
  background: #090b10; border: 1px solid var(--border);
}
.job-body { flex: 1; min-width: 0; }
.cover-editor { display: flex; gap: 12px; align-items: flex-start; }
.cover-box {
  width: 148px; flex-shrink: 0; background: #090b10; border: 1px solid var(--border);
  border-radius: var(--radius); overflow: hidden; text-align: center;
}
.cover-box img { display: block; width: 148px; height: 111px; object-fit: cover; background: #090b10; }
.cover-cap { font-size: 11px; color: var(--muted); padding: 4px 6px; border-top: 1px solid var(--border); }
.dl-split { display: grid; grid-template-columns: minmax(0, 1fr) 268px; gap: 12px; align-items: start; }
@media (max-width: 1120px) {
  .dl-split { grid-template-columns: 1fr; }
  .dl-preview-card { position: static !important; }
}
.dl-split > * { min-width: 0; }
.dl-preview-card {
  background: var(--panel); border: 1px solid var(--border);
  border-radius: var(--radius); padding: 12px; position: sticky; top: 16px;
}
.dl-preview-wrap {
  position: relative; width: 100%; aspect-ratio: 4 / 3; border-radius: var(--radius);
  overflow: hidden; background: #090b10; border: 1px solid var(--border);
}
.dl-preview-img {
  width: 100%; height: 100%; object-fit: cover; display: block;
}
.dl-preview-loading {
  position: absolute; inset: 0; display: none; align-items: center; justify-content: center;
  background: rgba(9,11,16,.78); color: var(--muted); font-size: 12px;
}
.dl-preview-loading.show { display: flex; }
.dl-desc-box {
  margin-top: 8px; background: var(--bg); border: 1px solid var(--border); border-radius: var(--radius);
  padding: 8px 10px; font-size: 12px; color: #c7d2e4; white-space: pre-wrap;
  word-break: break-word; max-height: 150px; overflow-y: auto; line-height: 1.45;
}
.table tbody tr { cursor: pointer; }
.table tbody tr:hover { background: rgba(56,189,248,.07); }
.table tbody tr.sel { background: rgba(56,189,248,.14); }
.dl-row-thumb {
  width: 44px; height: 33px; border-radius: 4px; object-fit: cover; display: block;
  background: #090b10; border: 1px solid var(--border); flex-shrink: 0;
}
.dl-name-cell { display: flex; gap: 8px; align-items: center; min-width: 0; }
.chk-label { display: inline-flex; align-items: center; gap: 5px; font-size: 12px; color: var(--muted); cursor: pointer; user-select: none; }
.kv { display: grid; grid-template-columns: 140px 1fr; gap: 4px 10px; font-size: 12px; margin-top: 8px; }
.kv .k { color: var(--muted); }
.kv .v { word-break: break-word; font-family: var(--font-mono); font-size: 11.5px; }
.toast {
  position: fixed; right: 20px; bottom: 20px; background: var(--panel-2);
  border: 1px solid var(--accent); color: #fff; padding: 9px 14px;
  border-radius: var(--radius); box-shadow: 0 8px 24px rgba(0,0,0,.45);
  max-width: 420px; z-index: 999; display: none;
}
.toast.show { display: block; }
.toast.err { border-color: var(--err); }
.drop-mask {
  position: fixed; inset: 10px; border-radius: var(--radius);
  background: rgba(15,18,24,.92); border: 2px dashed var(--accent);
  display: none; align-items: center; justify-content: center;
  font-size: 16px; font-weight: 600; color: var(--accent); z-index: 998; pointer-events: none;
}
.drop-mask.show { display: flex; }
.table { width: 100%; border-collapse: collapse; font-size: 12px; }
.table th, .table td { text-align: left; padding: 7px 6px; border-bottom: 1px solid var(--border); }
.table th { color: var(--muted); font-weight: 600; }
.muted { color: var(--muted); font-size: 12px; }
.small-note { font-size: 11.5px; color: var(--muted); margin-top: 4px; }
</style>
</head>
<body>
<div class="drop-mask" id="dropMask">松开鼠标载入 .vrca / .vrcw / 封面或文件夹</div>
<div class="app">
  <aside class="sidebar">
    <div class="brand">
      <h1>眠川 VRC 热上传</h1>
      <div class="sub">v2.0.3</div>
      <div class="lang-bar" id="langBar">
        <button class="lang-btn" data-lang="zh">中文</button>
        <button class="lang-btn" data-lang="en">EN</button>
        <button class="lang-btn" data-lang="ja">日本語</button>
        <button class="lang-btn" data-lang="ko">한국어</button>
      </div>
    </div>
    <nav class="nav">
      <button class="nav-btn active" data-page="avatar"><span>模型上传</span></button>
      <button class="nav-btn" data-page="world"><span>世界上传</span></button>
      <button class="nav-btn" data-page="scan"><span>文件夹扫描</span></button>
      <button class="nav-btn" data-page="queue"><span>上传队列</span><span id="queueBadge" class="badge hidden">0</span></button>
      <button class="nav-btn" data-page="download"><span>模型下载</span></button>
      <button class="nav-btn" data-page="receipts"><span>上传回执</span></button>
    </nav>
    <div class="account-card" id="accountBox">
      <div class="account-title">
        <span><span class="dot" id="authDot"></span><span id="authStatus">未登录</span></span>
      </div>
      <div id="loginForm">
        <div class="field"><input id="loginUser" type="text" placeholder="VRChat 用户名 / 邮箱" /></div>
        <div class="field"><input id="loginPass" type="password" placeholder="密码" /></div>
        <button class="primary" style="width:100%" id="btnLogin">登录 VRChat</button>
      </div>
      <div id="twoFaForm" style="display:none">
        <div class="small-note" id="twoFaHint" style="margin-bottom:6px">请输入 2FA 验证码</div>
        <div class="field"><input id="twoFaCode" type="text" placeholder="6位验证码" /></div>
        <div class="row">
          <button class="primary" style="flex:1" id="btnVerify2fa">验证</button>
          <button id="btnCancel2fa">返回</button>
        </div>
      </div>
      <div id="loggedInBox" style="display:none">
        <div id="authUserDisplay" style="font-weight:600;margin-bottom:3px;word-break:break-all"></div>
        <div id="authUserId" class="muted" style="font-family:Consolas,monospace;font-size:11px;margin-bottom:8px"></div>
        <div class="row">
          <button style="flex:1" id="btnWhoAmI">校验会话</button>
          <button class="danger" id="btnLogout">退出</button>
        </div>
      </div>
    </div>
    <div class="shortcuts">
      <button id="btnOpenLogs">日志目录</button>
      <button id="btnOpenReceipts">回执目录</button>
    </div>
  </aside>

  <main class="main">
    <!-- AVATAR -->
    <section class="page active" id="page-avatar">
      <h2>模型上传 (.vrca)</h2>
      <div class="card">
        <div class="field">
          <label>VRCA 文件路径 *</label>
          <div class="row">
            <input id="avPath" type="text" placeholder="选择 .vrca 文件..." />
            <button id="btnPickAv">浏览</button>
            <button id="btnPreflightAv">快速预检</button>
          </div>
        </div>
        <div class="grid-2">
          <div class="field">
            <label>模型名称</label>
            <input id="avName" type="text" placeholder="留空默认使用文件名" />
          </div>
          <div class="field">
            <label>可见范围</label>
            <select id="avRelease">
              <option value="private">Private (仅自己可见)</option>
              <option value="public">Public (公开)</option>
            </select>
          </div>
        </div>
        <div class="field">
          <label>模型简介</label>
          <textarea id="avDesc" placeholder="可选"></textarea>
        </div>
        <div class="field">
          <label>封面图片 (PNG/JPG/WebP，<= 3 MiB；留空自动使用内置默认封面)</label>
          <div class="cover-editor">
            <div class="cover-box">
              <img id="avCoverImg" alt="模型封面预览" />
              <div class="cover-cap" id="avCoverCap">内置默认封面</div>
            </div>
            <div style="flex:1;min-width:0">
              <div class="row">
                <input id="avCover" type="text" placeholder="留空使用默认封面" />
                <button id="btnPickAvCover">选择封面</button>
                <button id="btnClearAvCover">清空</button>
              </div>
              <div class="small-note" style="margin-top:8px">上传时将直接显示此封面，队列卡片也会同步展示缩略图。</div>
            </div>
          </div>
        </div>
        <div class="row">
          <button class="primary" id="btnStartAvatar">开始上传模型</button>
        </div>
        <div class="inline-job-bar" id="avInlineJob"></div>
      </div>
      <div class="card" id="avPreflightCard" style="display:none">
        <h3>预检报告</h3>
        <div id="avPreflightBody"></div>
      </div>
    </section>

    <!-- WORLD -->
    <section class="page" id="page-world">
      <h2>世界上传 (.vrcw)</h2>
      <div class="card">
        <div class="field">
          <label>PC 世界文件 (.vrcw)</label>
          <div class="row">
            <input id="wPcPath" type="text" placeholder="选择 PC .vrcw 文件..." />
            <button id="btnPickWPc">浏览</button>
            <button id="btnProbeWPc">探测信息</button>
          </div>
        </div>
        <div class="field">
          <label>Quest / Android 世界文件 (.vrcw，可选)</label>
          <div class="row">
            <input id="wQuestPath" type="text" placeholder="可选：选择 Quest .vrcw 文件..." />
            <button id="btnPickWQuest">浏览</button>
            <button id="btnClearWQuest">清空</button>
          </div>
        </div>
        <div class="grid-2">
          <div class="field">
            <label>世界名称</label>
            <input id="wName" type="text" placeholder="留空使用文件名或已有世界名称" />
          </div>
          <div class="field">
            <label>可见范围</label>
            <select id="wRelease">
              <option value="private">Private (私有)</option>
              <option value="public">Public (公开)</option>
            </select>
          </div>
        </div>
        <div class="field">
          <label>目标 World ID (留空则新建世界；填写已有 wrld_UUID 则更新该世界)</label>
          <input id="wWorldId" type="text" placeholder="例如 wrld_xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx（留空新建）" />
        </div>
        <div class="grid-2">
          <div class="field">
            <label>PC 外部 worldSignature (.txt，仅更新已有世界可用)</label>
            <div class="row">
              <input id="wPcSig" type="text" placeholder="可选：外部官方签名 .txt" disabled />
              <button id="btnPickWPcSig" disabled>选择</button>
            </div>
          </div>
          <div class="field">
            <label>Quest 外部 worldSignature (.txt，仅更新已有世界可用)</label>
            <div class="row">
              <input id="wQuestSig" type="text" placeholder="可选：外部官方签名 .txt" disabled />
              <button id="btnPickWQuestSig" disabled>选择</button>
            </div>
          </div>
        </div>
        <div class="field">
          <label>世界简介</label>
          <textarea id="wDesc" placeholder="可选"></textarea>
        </div>
        <div class="field">
          <label>世界封面 (留空使用默认封面)</label>
          <div class="cover-editor">
            <div class="cover-box">
              <img id="wCoverImg" alt="世界封面预览" />
              <div class="cover-cap" id="wCoverCap">内置默认封面</div>
            </div>
            <div style="flex:1;min-width:0">
              <div class="row">
                <input id="wCover" type="text" placeholder="留空使用默认封面" />
                <button id="btnPickWCover">选择封面</button>
                <button id="btnClearWCover">清空</button>
              </div>
              <div class="small-note" style="margin-top:8px">新建世界或未指定已有封面时使用此图，队列卡片同步展示缩略图。</div>
            </div>
          </div>
        </div>
        <div class="row">
          <button class="primary" id="btnStartWorld">开始上传世界</button>
        </div>
        <div class="inline-job-bar" id="wInlineJob"></div>
      </div>
      <div class="card" id="wProbeCard" style="display:none">
        <h3>世界包探测结果</h3>
        <div id="wProbeBody"></div>
      </div>
    </section>

    <!-- SCAN -->
    <section class="page" id="page-scan">
      <h2>文件夹扫描</h2>
      <div class="card">
        <div class="row">
          <input id="scanDir" type="text" placeholder="选择待扫描目录，或直接拖入文件夹..." />
          <button id="btnPickScanDir">选择目录</button>
          <button class="primary" id="btnRunScan">开始扫描</button>
        </div>
      </div>
      <div class="card">
        <div class="row" style="justify-content:space-between;margin-bottom:10px">
          <h3 style="margin:0">扫描结果 (<span id="scanCount">0</span>)</h3>
          <button class="primary" id="btnQueueAllScan" style="display:none">全部加入队列</button>
        </div>
        <div id="scanList" class="muted">尚未扫描。</div>
      </div>
    </section>

    <!-- QUEUE & RESUME -->
    <section class="page" id="page-queue">
      <h2>上传队列与断点续传</h2>
      <div class="card">
        <div class="row" style="justify-content:space-between;margin-bottom:10px">
          <h3 style="margin:0">任务列表</h3>
          <div class="row">
            <button id="btnClearFinished">清理已结束</button>
            <button id="btnRefreshQueue">刷新状态</button>
          </div>
        </div>
        <div id="jobsList" class="muted">当前没有任务。</div>
      </div>
      <div class="card">
        <h3 style="margin-bottom:4px">可恢复断点 (_runtime/checkpoints)</h3>
        <div class="small-note" style="margin-bottom:10px">仅显示已失败、已停止或上次意外中断的任务断点；正在运行中的任务不会出现在这里。</div>
        <div id="checkpointsList" class="muted">暂无未完成断点。</div>
      </div>
    </section>

    <!-- DOWNLOAD -->
    <section class="page" id="page-download">
      <h2>我的模型下载</h2>
      <div class="card">
        <div class="row">
          <input id="dlSearch" type="text" placeholder="搜索模型名称 / 简介 / Avatar ID / File ID..." />
          <button class="primary" id="btnLoadVrcaList">拉取模型列表</button>
          <button id="btnDlSelectAll">全选</button>
          <button id="btnDownloadSelected">下载所选模型</button>
        </div>
        <div class="row" style="margin-top:10px;gap:16px;flex-wrap:wrap">
          <label class="chk-label"><input type="checkbox" id="dlWithCover" checked /> 同时下载封面图片 (cover.png/jpg)</label>
          <label class="chk-label"><input type="checkbox" id="dlWithDesc" checked /> 同时保存模型简介 (简介.txt，非空时写入)</label>
        </div>
        <div id="dlProgressNote" class="small-note" style="margin-top:8px"></div>
      </div>
      <div class="dl-split">
        <div class="card" style="margin-bottom:0;overflow-x:auto">
          <div id="dlList" class="muted">请点击“拉取模型列表”。</div>
        </div>
        <div class="dl-preview-card" id="dlPreviewCard">
          <div class="dl-preview-wrap">
            <img id="dlPrevImg" class="dl-preview-img" alt="模型封面预览" />
            <div id="dlPrevLoading" class="dl-preview-loading">封面加载中...</div>
          </div>
          <div id="dlPrevName" style="font-weight:600;margin-top:10px;font-size:14px">未选择模型</div>
          <div id="dlPrevMeta" class="small-note">点击左侧列表中的模型查看封面与简介。</div>
          <div id="dlPrevActions" class="row" style="margin-top:8px;display:none">
            <button id="btnCopyDlAvatarId" style="flex:1">复制 Avatar ID</button>
          </div>
          <div style="font-size:11.5px;color:var(--muted);margin-top:10px">模型简介</div>
          <div id="dlPrevDesc" class="dl-desc-box">暂无简介</div>
        </div>
      </div>
    </section>

    <!-- RECEIPTS -->
    <section class="page" id="page-receipts">
      <h2>上传回执与历史</h2>
      <div class="card">
        <div class="row">
          <input id="rcptSearch" type="text" placeholder="按名称、avtr_/wrld_ ID 或平台搜索..." />
          <button class="primary" id="btnLoadReceipts">刷新回执</button>
        </div>
      </div>
      <div id="receiptsList" class="muted">暂无上传回执。</div>
    </section>
  </main>
</div>

<div class="toast" id="toast"></div>

<script>
(function() {
  let reqSeq = 1;
  const pending = new Map();
  const state = {
    jobs: [],
    jobLogs: {},
    expandedLogs: {},
    checkpoints: [],
    vrcaFiles: [],
    scanEntries: [],
    receipts: [],
    localImgCache: {},
    remoteImgCache: {},
    selectedDlId: "",
    selectedDlIds: new Set(),
    activePage: "avatar",
    lastInlineJobId: { avatar: "", world: "" },
    pending2faUser: "",
    pending2faType: "totp"
  };

  async function loadLocalCoverData(path) {
    const key = (path || "").trim();
    if (state.localImgCache[key]) return state.localImgCache[key];
    const r = await ipcCall("preview_local_image", { path: key });
    state.localImgCache[key] = r;
    return r;
  }

  async function refreshFormCover(inputId, imgId, capId) {
    const path = document.getElementById(inputId).value.trim();
    const img = document.getElementById(imgId);
    const cap = document.getElementById(capId);
    try {
      const r = await loadLocalCoverData(path);
      if (img && r && r.data_url) img.src = r.data_url;
      if (cap) cap.textContent = r.is_default ? "内置默认封面" : (path.split(/[\\/]/).pop() || "已选封面");
    } catch (e) {
      if (cap) cap.textContent = "预览失败";
    }
  }

  function ipcCall(cmd, payload) {
    return new Promise((resolve, reject) => {
      const id = reqSeq++;
      pending.set(id, { resolve, reject });
      window.ipc.postMessage(JSON.stringify({ id, cmd, payload: payload || {} }));
    });
  }

  window.__onIpcResponse = function(id, ok, data) {
    const entry = pending.get(id);
    if (!entry) return;
    pending.delete(id);
    if (ok) entry.resolve(data);
    else entry.reject(new Error(typeof data === "string" ? data : JSON.stringify(data)));
  };

  window.__onIpcEvent = function(event, payload) {
    if (event === "drag_hover") {
      document.getElementById("dropMask").classList.toggle("show", !!(payload && payload.hover));
      return;
    }
    if (event === "files_dropped" && payload && Array.isArray(payload.items)) {
      handleDroppedFiles(payload.items);
      return;
    }
    if (event === "job_update") {
      const prev = state.jobs.find(j => j.job_id === payload.job_id);
      const structureChanged = !prev || prev.state !== payload.state || (!!prev.resource_id !== !!payload.resource_id) || (!!prev.error !== !!payload.error);
      upsertJob(payload);
      if (structureChanged || !updateJobCardInPlace(payload)) {
        renderJobs();
      }
      renderInlineJob(payload);
      updateQueueBadge();
    } else if (event === "job_log") {
      const id = payload.job_id;
      if (!state.jobLogs[id]) state.jobLogs[id] = [];
      state.jobLogs[id].push(payload.line);
      if (state.jobLogs[id].length > 1200) state.jobLogs[id].shift();
      const box = document.getElementById("logbox-" + id);
      if (box) {
        box.textContent = state.jobLogs[id].join("\n");
        box.scrollTop = box.scrollHeight;
      }
    } else if (event === "checkpoints_changed") {
      loadCheckpoints();
    } else if (event === "receipt_added") {
      loadReceipts();
      loadCheckpoints();
    } else if (event === "download_progress") {
      const el = document.getElementById("dlProgressNote");
      if (el) el.textContent = payload.message || "";
    } else if (event === "remote_image_ready") {
      if (payload && payload.id && payload.data_url) {
        state.remoteImgCache[payload.id] = payload.data_url;
        if (payload.url) state.remoteImgCache[payload.url] = payload.data_url;
        const rowImg = document.getElementById("dl-thumb-" + payload.id);
        if (rowImg) rowImg.src = payload.data_url;
        if (state.selectedDlId === payload.id) {
          const prevImg = document.getElementById("dlPrevImg");
          const loading = document.getElementById("dlPrevLoading");
          if (prevImg) prevImg.src = payload.data_url;
          if (loading) loading.classList.remove("show");
        }
      }
    }
  };

  function toast(msg, isErr) {
    const el = document.getElementById("toast");
    el.textContent = msg;
    el.className = "toast show" + (isErr ? " err" : "");
    clearTimeout(toast._t);
    toast._t = setTimeout(() => { el.className = "toast"; }, 4200);
  }

  function esc(s) {
    return String(s == null ? "" : s)
      .replace(/&/g, "&amp;").replace(/</g, "&lt;")
      .replace(/>/g, "&gt;").replace(/"/g, "&quot;");
  }

  function fmtBytes(n) {
    if (!n || n < 0) return "-";
    if (n < 1024) return n + " B";
    if (n < 1048576) return (n / 1024).toFixed(1) + " KiB";
    if (n < 1073741824) return (n / 1048576).toFixed(2) + " MiB";
    return (n / 1073741824).toFixed(2) + " GiB";
  }

  function handleDroppedFiles(items) {
    if (!items || !items.length) return;
    const first = items[0];
    if (first.is_dir) {
      document.getElementById("scanDir").value = first.path;
      switchPage("scan");
      document.getElementById("btnRunScan").click();
      return;
    }
    for (const it of items) {
      const p = String(it.path || "");
      const low = p.toLowerCase();
      if (low.endsWith(".vrca")) {
        document.getElementById("avPath").value = p;
        if (!document.getElementById("avName").value.trim()) {
          document.getElementById("avName").value = p.split(/[\\/]/).pop().replace(/\.vrca$/i, "");
        }
        switchPage("avatar");
        toast(translateText("已载入：") + p.split(/[\\/]/).pop());
      } else if (low.endsWith(".vrcw")) {
        if (state.activePage === "world" && document.getElementById("wPcPath").value.trim() && !document.getElementById("wQuestPath").value.trim()) {
          document.getElementById("wQuestPath").value = p;
        } else {
          document.getElementById("wPcPath").value = p;
          if (!document.getElementById("wName").value.trim()) {
            document.getElementById("wName").value = p.split(/[\\/]/).pop().replace(/\.vrcw$/i, "");
          }
        }
        switchPage("world");
        toast(translateText("已载入：") + p.split(/[\\/]/).pop());
      } else if (/\.(png|jpe?g|webp)$/i.test(low)) {
        if (state.activePage === "world") {
          document.getElementById("wCover").value = p;
          refreshFormCover("wCover", "wCoverImg", "wCoverCap");
        } else {
          document.getElementById("avCover").value = p;
          refreshFormCover("avCover", "avCoverImg", "avCoverCap");
        }
        toast(translateText("已载入封面：") + p.split(/[\\/]/).pop());
      }
    }
  }

  function renderInlineJob(job) {
    if (!job) return;
    const kind = job.kind === "world" ? "world" : "avatar";
    if (state.lastInlineJobId[kind] !== job.job_id) return;
    const box = document.getElementById(kind === "world" ? "wInlineJob" : "avInlineJob");
    if (!box) return;
    const barCls = job.state === "completed" ? " ok" : (job.state === "running" ? "" : " err");
    box.classList.add("show");
    box.innerHTML =
      '<div class="row" style="justify-content:space-between;flex-wrap:wrap">' +
      '<div><b>' + esc(job.name) + '</b> <span class="muted">' + esc(job.stage || jobStateLabel(job.state)) + ' · ' + job.total_progress + '%</span></div>' +
      '<button onclick="window.__goQueue()" style="padding:3px 9px;font-size:11.5px">查看队列</button>' +
      '</div>' +
      '<div class="progress-track"><div class="progress-bar' + barCls + '" style="width:' + job.total_progress + '%"></div></div>';
  }
  window.__goQueue = function() { switchPage("queue"); };

  function confirmInline(btn, origText, onConfirm) {
    if (!btn) { onConfirm(); return; }
    if (btn.dataset.armed === "1") {
      clearTimeout(btn._armT);
      btn.dataset.armed = "";
      btn.textContent = origText;
      onConfirm();
      return;
    }
    btn.dataset.armed = "1";
    btn.textContent = translateText("确认？");
    clearTimeout(btn._armT);
    btn._armT = setTimeout(() => {
      btn.dataset.armed = "";
      btn.textContent = translateText(origText);
    }, 2500);
  }

  // Navigation
  function switchPage(page) {
    state.activePage = page;
    document.querySelectorAll(".nav-btn").forEach(b => b.classList.toggle("active", b.dataset.page === page));
    document.querySelectorAll(".page").forEach(p => p.classList.toggle("active", p.id === "page-" + page));
    if (page === "queue") { refreshQueue(); }
    if (page === "receipts") { loadReceipts(); }
  }
  document.querySelectorAll(".nav-btn").forEach(btn => {
    btn.addEventListener("click", () => switchPage(btn.dataset.page));
  });

  // Auth
  function setAuthUI(loggedIn, display, userId) {
    document.getElementById("authDot").className = "dot" + (loggedIn ? " on" : "");
    document.getElementById("authStatus").textContent = loggedIn ? "已登录" : "未登录";
    document.getElementById("loginForm").style.display = loggedIn ? "none" : "block";
    document.getElementById("twoFaForm").style.display = "none";
    document.getElementById("loggedInBox").style.display = loggedIn ? "block" : "none";
    document.getElementById("authUserDisplay").textContent = display || "";
    document.getElementById("authUserId").textContent = userId || "";
  }

  async function initAuth() {
    try {
      const info = await ipcCall("auth_status");
      if (info && info.logged_in) {
        setAuthUI(true, info.display_name || info.username, info.user_id || "");
      } else {
        setAuthUI(false);
      }
    } catch (e) {}
  }

  document.getElementById("btnLogin").addEventListener("click", async () => {
    const username = document.getElementById("loginUser").value.trim();
    const password = document.getElementById("loginPass").value;
    if (!username || !password) return toast("请输入用户名和密码", true);
    const btn = document.getElementById("btnLogin");
    btn.disabled = true; btn.textContent = "登录中...";
    try {
      const res = await ipcCall("login_start", { username, password });
      if (res.needs_2fa) {
        state.pending2faUser = username;
        state.pending2faType = res.two_factor_type || "totp";
        document.getElementById("loginForm").style.display = "none";
        document.getElementById("twoFaForm").style.display = "block";
        document.getElementById("twoFaHint").textContent =
          state.pending2faType === "email" ? "请输入邮箱一次性验证码 (Email OTP)" : "请输入验证器 6 位动态码 (TOTP)";
        toast("需要二次验证 (2FA)");
      } else if (res.success) {
        document.getElementById("loginPass").value = "";
        setAuthUI(true, res.display_name, res.user_id);
        toast("登录成功：" + res.display_name);
      } else {
        toast(res.error || "登录失败", true);
      }
    } catch (e) {
      toast(e.message, true);
    } finally {
      btn.disabled = false; btn.textContent = "登录 VRChat";
    }
  });

  document.getElementById("loginPass").addEventListener("keydown", e => {
    if (e.key === "Enter") document.getElementById("btnLogin").click();
  });
  document.getElementById("twoFaCode").addEventListener("keydown", e => {
    if (e.key === "Enter") document.getElementById("btnVerify2fa").click();
  });
  document.addEventListener("keydown", e => {
    if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
      if (state.activePage === "avatar") document.getElementById("btnStartAvatar").click();
      else if (state.activePage === "world") document.getElementById("btnStartWorld").click();
    }
  });

  document.getElementById("btnVerify2fa").addEventListener("click", async () => {
    const btn = document.getElementById("btnVerify2fa");
    const code = document.getElementById("twoFaCode").value.trim();
    if (!code) return toast("请输入验证码", true);
    btn.disabled = true;
    try {
      const res = await ipcCall("login_verify_2fa", {
        username: state.pending2faUser,
        code,
        two_factor_type: state.pending2faType
      });
      if (res.success) {
        document.getElementById("twoFaCode").value = "";
        document.getElementById("loginPass").value = "";
        setAuthUI(true, res.display_name, res.user_id);
        toast("2FA 验证通过：" + res.display_name);
      } else {
        toast(res.error || "2FA 验证失败", true);
      }
    } catch (e) { toast(e.message, true); }
    finally { btn.disabled = false; }
  });

  document.getElementById("btnCancel2fa").addEventListener("click", () => {
    document.getElementById("twoFaForm").style.display = "none";
    document.getElementById("loginForm").style.display = "block";
  });

  document.getElementById("btnWhoAmI").addEventListener("click", async () => {
    try {
      const r = await ipcCall("who_am_i");
      if (r.logged_in) {
        setAuthUI(true, r.display_name, r.user_id);
        toast("会话有效：" + r.display_name);
      } else {
        setAuthUI(false);
        toast("会话已过期，请重新登录", true);
      }
    } catch (e) { toast(e.message, true); }
  });

  document.getElementById("btnLogout").addEventListener("click", async () => {
    await ipcCall("logout");
    setAuthUI(false);
    toast("已退出登录");
  });

  document.getElementById("btnOpenLogs").addEventListener("click", () => ipcCall("open_dir", { kind: "logs" }));
  document.getElementById("btnOpenReceipts").addEventListener("click", () => ipcCall("open_dir", { kind: "receipts" }));

  // Avatar page
  document.getElementById("btnPickAv").addEventListener("click", async () => {
    const p = await ipcCall("pick_file", { title: "选择 VRCA 文件", filters: ["vrca"] });
    if (p && p.path) {
      document.getElementById("avPath").value = p.path;
      if (!document.getElementById("avName").value.trim()) {
        const fname = p.path.split(/[\\/]/).pop().replace(/\.vrca$/i, "");
        document.getElementById("avName").value = fname;
      }
    }
  });
  document.getElementById("btnPickAvCover").addEventListener("click", async () => {
    const p = await ipcCall("pick_file", { title: "选择封面图片", filters: ["png", "jpg", "jpeg", "webp"] });
    if (p && p.path) {
      document.getElementById("avCover").value = p.path;
      refreshFormCover("avCover", "avCoverImg", "avCoverCap");
    }
  });
  document.getElementById("btnClearAvCover").addEventListener("click", () => {
    document.getElementById("avCover").value = "";
    refreshFormCover("avCover", "avCoverImg", "avCoverCap");
  });
  document.getElementById("avCover").addEventListener("change", () => refreshFormCover("avCover", "avCoverImg", "avCoverCap"));

  document.getElementById("btnPreflightAv").addEventListener("click", async () => {
    const path = document.getElementById("avPath").value.trim();
    if (!path) return toast("请先选择 .vrca 文件", true);
    const btn = document.getElementById("btnPreflightAv");
    btn.disabled = true; btn.textContent = "预检中...";
    try {
      const r = await ipcCall("preflight_avatar", { path });
      const card = document.getElementById("avPreflightCard");
      card.style.display = "block";
      const itemsHtml = (r.items || []).map(it => {
        const cls = it.level === "ERROR" || it.level === "BUILD_REQUIRED" ? "err" : (it.level === "WARN" || it.level === "REPAIRABLE" ? "warn" : "ok");
        return '<div style="margin:4px 0"><span class="pill ' + cls + '">' + esc(it.level) + '</span> <b>' + esc(it.code) + '</b> — ' + esc(it.message) + '</div>';
      }).join("");
      document.getElementById("avPreflightBody").innerHTML =
        '<div class="kv">' +
        '<div class="k">文件大小</div><div class="v">' + fmtBytes(r.file_size) + ' (解压后 ' + fmtBytes(r.uncompressed_size) + ')</div>' +
        '<div class="k">Unity 版本 / 平台</div><div class="v">' + esc(r.unity_version) + ' / Platform ' + esc(r.target_platform) + '</div>' +
        '<div class="k">压缩 / BlockDir</div><div class="v">' + esc(r.compression) + ' / BlockDirAtEnd=' + esc(r.block_dir_at_end) + '</div>' +
        '<div class="k">原始 Blueprint ID</div><div class="v">' + esc(r.blueprint_id || "(未检测到)") + '</div>' +
        '</div><div style="margin-top:10px">' + itemsHtml + '</div>';
    } catch (e) { toast(e.message, true); }
    finally { btn.disabled = false; btn.textContent = "快速预检"; }
  });

  document.getElementById("btnStartAvatar").addEventListener("click", async () => {
    const req = {
      vrca_path: document.getElementById("avPath").value.trim(),
      name: document.getElementById("avName").value.trim(),
      description: document.getElementById("avDesc").value,
      image_path: document.getElementById("avCover").value.trim(),
      release_status: document.getElementById("avRelease").value
    };
    if (!req.vrca_path) return toast("请选择 .vrca 文件", true);
    try {
      const job = await ipcCall("start_avatar_upload", req);
      upsertJob(job);
      state.lastInlineJobId.avatar = job.job_id;
      renderInlineJob(job);
      updateQueueBadge();
      toast("已加入上传队列：" + job.name);
    } catch (e) { toast(e.message, true); }
  });

  // World page
  function syncWorldSigControls() {
    const id = document.getElementById("wWorldId").value.trim();
    const valid = /^wrld_[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$/.test(id);
    ["wPcSig", "btnPickWPcSig", "wQuestSig", "btnPickWQuestSig"].forEach(k => {
      document.getElementById(k).disabled = !valid;
    });
    if (!valid) {
      document.getElementById("wPcSig").value = "";
      document.getElementById("wQuestSig").value = "";
    }
  }
  document.getElementById("wWorldId").addEventListener("input", syncWorldSigControls);

  document.getElementById("btnPickWPc").addEventListener("click", async () => {
    const p = await ipcCall("pick_file", { title: "选择 PC .vrcw 文件", filters: ["vrcw"] });
    if (p && p.path) {
      document.getElementById("wPcPath").value = p.path;
      if (!document.getElementById("wName").value.trim()) {
        document.getElementById("wName").value = p.path.split(/[\\/]/).pop().replace(/\.vrcw$/i, "");
      }
    }
  });
  document.getElementById("btnPickWQuest").addEventListener("click", async () => {
    const p = await ipcCall("pick_file", { title: "选择 Quest .vrcw 文件", filters: ["vrcw"] });
    if (p && p.path) document.getElementById("wQuestPath").value = p.path;
  });
  document.getElementById("btnClearWQuest").addEventListener("click", () => { document.getElementById("wQuestPath").value = ""; });
  document.getElementById("btnPickWPcSig").addEventListener("click", async () => {
    const p = await ipcCall("pick_file", { title: "选择 PC 世界签名 .txt", filters: ["txt"] });
    if (p && p.path) document.getElementById("wPcSig").value = p.path;
  });
  document.getElementById("btnPickWQuestSig").addEventListener("click", async () => {
    const p = await ipcCall("pick_file", { title: "选择 Quest 世界签名 .txt", filters: ["txt"] });
    if (p && p.path) document.getElementById("wQuestSig").value = p.path;
  });
  document.getElementById("btnPickWCover").addEventListener("click", async () => {
    const p = await ipcCall("pick_file", { title: "选择世界封面", filters: ["png", "jpg", "jpeg", "webp"] });
    if (p && p.path) {
      document.getElementById("wCover").value = p.path;
      refreshFormCover("wCover", "wCoverImg", "wCoverCap");
    }
  });
  document.getElementById("btnClearWCover").addEventListener("click", () => {
    document.getElementById("wCover").value = "";
    refreshFormCover("wCover", "wCoverImg", "wCoverCap");
  });
  document.getElementById("wCover").addEventListener("change", () => refreshFormCover("wCover", "wCoverImg", "wCoverCap"));

  document.getElementById("btnProbeWPc").addEventListener("click", async () => {
    const path = document.getElementById("wPcPath").value.trim();
    if (!path) return toast("请先选择 PC .vrcw 文件", true);
    const btn = document.getElementById("btnProbeWPc");
    btn.disabled = true; btn.textContent = "探测中...";
    try {
      const info = await ipcCall("probe_world", { path });
      document.getElementById("wProbeCard").style.display = "block";
      document.getElementById("wProbeBody").innerHTML =
        '<div class="kv">' +
        '<div class="k">目标平台</div><div class="v">' + esc(info.platform_name) + ' (' + esc(info.platform) + ')</div>' +
        '<div class="k">Unity 版本</div><div class="v">' + esc(info.unity_version) + '</div>' +
        '<div class="k">源包 World ID</div><div class="v">' + esc(info.world_id) + '</div>' +
        '<div class="k">主场景节点</div><div class="v">' + esc(info.scene_name) + '</div>' +
        '<div class="k">VRCF 内嵌签名</div><div class="v">' + (info.has_embedded_signature ? "已检测到内嵌签名" : "无内嵌签名") + '</div>' +
        '</div>';
    } catch (e) { toast(e.message, true); }
    finally { btn.disabled = false; btn.textContent = "探测信息"; }
  });

  document.getElementById("btnStartWorld").addEventListener("click", async () => {
    const req = {
      pc_vrcw_path: document.getElementById("wPcPath").value.trim(),
      quest_vrcw_path: document.getElementById("wQuestPath").value.trim(),
      name: document.getElementById("wName").value.trim(),
      description: document.getElementById("wDesc").value,
      image_path: document.getElementById("wCover").value.trim(),
      release_status: document.getElementById("wRelease").value,
      world_id: document.getElementById("wWorldId").value.trim(),
      pc_signature_path: document.getElementById("wPcSig").value.trim(),
      quest_signature_path: document.getElementById("wQuestSig").value.trim()
    };
    if (!req.pc_vrcw_path && !req.quest_vrcw_path) return toast("请至少选择一个 .vrcw 文件", true);
    try {
      const job = await ipcCall("start_world_upload", req);
      upsertJob(job);
      state.lastInlineJobId.world = job.job_id;
      renderInlineJob(job);
      updateQueueBadge();
      toast("世界任务已启动：" + job.name);
    } catch (e) { toast(e.message, true); }
  });

  // Scan page
  document.getElementById("btnPickScanDir").addEventListener("click", async () => {
    const r = await ipcCall("pick_folder", { title: "选择包含 VRCA / VRCW 的目录" });
    if (r && r.path) document.getElementById("scanDir").value = r.path;
  });
  document.getElementById("btnRunScan").addEventListener("click", async () => {
    const path = document.getElementById("scanDir").value.trim();
    if (!path) return toast("请选择扫描目录", true);
    try {
      const entries = await ipcCall("scan_folder", { path });
      state.scanEntries = entries || [];
      document.getElementById("scanCount").textContent = state.scanEntries.length;
      renderScan();
    } catch (e) { toast(e.message, true); }
  });

  function renderScan() {
    const el = document.getElementById("scanList");
    const btnAll = document.getElementById("btnQueueAllScan");
    if (btnAll) btnAll.style.display = state.scanEntries.length ? "inline-block" : "none";
    if (!state.scanEntries.length) { el.innerHTML = '<div class="muted">未发现 .vrca / .vrcw 文件。</div>'; return; }
    el.innerHTML = state.scanEntries.map((item, idx) =>
      '<div class="list-item">' +
      '<div class="row" style="justify-content:space-between;flex-wrap:wrap">' +
      '<div><b>' + esc(item.name) + '</b> <span class="pill">' + esc(item.platform_label) + '</span> <span class="muted">' + fmtBytes(item.size_bytes) + '</span></div>' +
      '<div class="row"><button class="primary" onclick="window.__queueScanItem(' + idx + ', this)">加入队列</button><button onclick="window.__loadScan(' + idx + ')">载入表单</button></div>' +
      '</div>' +
      '<div class="small-note">' + esc(item.pc_path || item.quest_path) + '</div>' +
      (item.cover_path ? '<div class="small-note">封面: ' + esc(item.cover_path) + '</div>' : '') +
      (item.warning ? '<div class="small-note" style="color:var(--warn)">' + esc(item.warning) + '</div>' : '') +
      '</div>'
    ).join("");
  }

  async function enqueueScanEntry(item) {
    if (item.kind === "avatar") {
      return await ipcCall("start_avatar_upload", {
        vrca_path: item.pc_path,
        name: item.name || "",
        description: item.description_preview || "",
        image_path: item.cover_path || "",
        release_status: "private"
      });
    } else {
      return await ipcCall("start_world_upload", {
        pc_vrcw_path: item.pc_path || "",
        quest_vrcw_path: item.quest_path || "",
        name: item.name || "",
        description: item.description_preview || "",
        image_path: item.cover_path || "",
        release_status: "private",
        world_id: item.world_id_hint || "",
        pc_signature_path: "",
        quest_signature_path: ""
      });
    }
  }

  window.__queueScanItem = async function(idx, btnEl) {
    const item = state.scanEntries[idx];
    if (!item) return;
    if (btnEl) btnEl.disabled = true;
    try {
      const job = await enqueueScanEntry(item);
      upsertJob(job);
      updateQueueBadge();
      toast("已加入上传队列：" + job.name);
    } catch (e) { toast(e.message, true); }
    finally { if (btnEl) btnEl.disabled = false; }
  };

  document.getElementById("btnQueueAllScan").addEventListener("click", async () => {
    if (!state.scanEntries.length) return;
    const btn = document.getElementById("btnQueueAllScan");
    btn.disabled = true;
    let ok = 0, fail = 0;
    for (const item of state.scanEntries) {
      try {
        const job = await enqueueScanEntry(item);
        upsertJob(job);
        ok++;
      } catch (e) { fail++; }
    }
    updateQueueBadge();
    btn.disabled = false;
    toast("已批量加入队列：" + ok + (fail ? ("，失败 " + fail) : ""));
  });

  window.__loadScan = function(idx) {
    const item = state.scanEntries[idx];
    if (!item) return;
    if (item.kind === "avatar") {
      document.getElementById("avPath").value = item.pc_path;
      document.getElementById("avName").value = item.name;
      document.getElementById("avCover").value = item.cover_path || "";
      document.getElementById("avDesc").value = item.description_preview || "";
      refreshFormCover("avCover", "avCoverImg", "avCoverCap");
      switchPage("avatar");
    } else {
      document.getElementById("wPcPath").value = item.pc_path || "";
      document.getElementById("wQuestPath").value = item.quest_path || "";
      document.getElementById("wName").value = item.name;
      document.getElementById("wCover").value = item.cover_path || "";
      document.getElementById("wDesc").value = item.description_preview || "";
      document.getElementById("wWorldId").value = item.world_id_hint || "";
      syncWorldSigControls();
      refreshFormCover("wCover", "wCoverImg", "wCoverCap");
      switchPage("world");
    }
    toast("已载入：" + item.name);
  };

  // Queue & Checkpoints
  function upsertJob(job) {
    const idx = state.jobs.findIndex(j => j.job_id === job.job_id);
    if (idx >= 0) state.jobs[idx] = job;
    else state.jobs.unshift(job);
  }

  function updateQueueBadge() {
    const active = state.jobs.filter(j => j.state === "running").length;
    const b = document.getElementById("queueBadge");
    b.textContent = active;
    b.classList.toggle("hidden", active === 0);
  }

  async function refreshQueue() {
    try {
      state.jobs = await ipcCall("list_jobs");
      renderJobs();
      await loadCheckpoints();
      updateQueueBadge();
    } catch (e) {}
  }

  async function loadCheckpoints() {
    try {
      state.checkpoints = await ipcCall("list_checkpoints");
      renderCheckpoints();
      updateQueueBadge();
    } catch (e) {}
  }

  document.getElementById("btnRefreshQueue").addEventListener("click", refreshQueue);
  document.getElementById("btnClearFinished").addEventListener("click", ev => {
    confirmInline(ev.currentTarget, "清理已结束", async () => {
      try {
        const r = await ipcCall("clear_finished_jobs");
        toast("已清理 " + (r.removed || 0) + " 条已结束任务");
        refreshQueue();
      } catch (e) { toast(e.message, true); }
    });
  });

  function jobStateLabel(st) {
    if (st === "completed") return "已完成";
    if (st === "running") return "运行中";
    if (st === "cancelled") return "已停止";
    return "失败";
  }

  function updateJobCardInPlace(j) {
    const card = document.querySelector('#jobsList .list-item[data-job-id="' + j.job_id + '"]');
    if (!card) return false;
    const stageEl = card.querySelector(".js-stage");
    const barEl = card.querySelector(".js-bar");
    const localEl = card.querySelector(".js-local");
    const uploadEl = card.querySelector(".js-upload");
    const secEl = card.querySelector(".js-sec");
    const totalEl = card.querySelector(".js-total");
    if (!stageEl || !barEl || !localEl || !uploadEl || !secEl || !totalEl) return false;
    stageEl.textContent = j.stage;
    barEl.style.width = j.total_progress + "%";
    totalEl.textContent = j.total_progress + "%";
    localEl.textContent = "本地处理: " + j.local_progress + "%";
    uploadEl.textContent = "文件上传: " + j.upload_progress + "%";
    secEl.textContent = "服务端校验: " + j.security_progress + "%";
    return true;
  }

  function jobKindBadge(kind, platform) {
    const plat = platform === "standalonewindows" ? "PC" : (platform === "android" ? "Quest" : platform);
    if (kind === "world") return '<span class="pill"><span class="kind-dot world"></span>世界 · ' + esc(plat) + '</span>';
    return '<span class="pill"><span class="kind-dot avatar"></span>模型 · ' + esc(plat) + '</span>';
  }

  function hydrateJobThumb(jobId, imagePath) {
    const key = (imagePath || "").trim();
    const img = document.getElementById("job-thumb-" + jobId);
    if (!img) return;
    if (state.localImgCache[key] && state.localImgCache[key].data_url) {
      img.src = state.localImgCache[key].data_url;
      return;
    }
    loadLocalCoverData(key).then(r => {
      const target = document.getElementById("job-thumb-" + jobId);
      if (target && r && r.data_url) target.src = r.data_url;
    }).catch(() => {});
  }

  function renderJobs() {
    const el = document.getElementById("jobsList");
    if (!state.jobs.length) { el.innerHTML = '<div class="muted">当前没有任务。</div>'; return; }
    el.innerHTML = state.jobs.map(j => {
      const pillCls = j.state === "completed" ? "ok" : (j.state === "running" ? "run" : "err");
      const barCls = j.state === "completed" ? " ok" : (j.state === "running" ? "" : " err");
      const kindCls = j.kind === "world" ? " kind-world" : " kind-avatar";
      const openLog = !!state.expandedLogs[j.job_id];
      const logsText = (state.jobLogs[j.job_id] || []).join("\n");
      const timeInfo = j.finished_at
        ? ('开始: ' + esc(j.started_at) + ' | 结束: ' + esc(j.finished_at))
        : ('开始: ' + esc(j.started_at || "-"));
      const cached = state.localImgCache[(j.image_path || "").trim()];
      const thumbSrc = cached && cached.data_url ? (' src="' + cached.data_url + '"') : '';
      return '<div class="list-item" data-job-id="' + esc(j.job_id) + '">' +
        '<div class="job-layout">' +
        '<img class="job-thumb" id="job-thumb-' + esc(j.job_id) + '"' + thumbSrc + ' alt="封面" />' +
        '<div class="job-body">' +
        '<div class="job-head">' +
        '<div class="job-head-left">' + jobKindBadge(j.kind, j.platform) + ' <b>' + esc(j.name) + '</b> ' +
        '<span class="pill ' + pillCls + '">' + jobStateLabel(j.state) + '</span></div>' +
        '<div class="job-head-acts">' +
        (j.resource_id ? '<button onclick="window.__copyText(\'' + esc(j.resource_id) + '\')">复制 ID</button>' : '') +
        (j.state === "running" ? '<button class="danger" onclick="window.__cancelJob(\'' + esc(j.job_id) + '\', this)">停止</button>' : '') +
        '<button onclick="window.__toggleLog(\'' + esc(j.job_id) + '\')">' + (openLog ? '隐藏日志' : '查看日志') + '</button>' +
        '<button onclick="window.__openLogFile(\'' + esc(j.job_id) + '\')">记事本打开</button>' +
        '</div></div>' +
        '<div class="job-stage-line js-stage">' + esc(j.stage) + '</div>' +
        '<div class="job-meta"><span>任务编号: <code>#' + esc(j.job_id) + '</code></span><span>' + timeInfo + '</span><span>总进度: <b class="js-total">' + j.total_progress + '%</b></span></div>' +
        '<div class="progress-wrap"><div class="progress-track"><div class="progress-bar' + barCls + ' js-bar" style="width:' + j.total_progress + '%"></div></div>' +
        '<div class="stage-line">' +
        '<span class="js-local">本地处理: ' + j.local_progress + '%</span>' +
        '<span class="js-upload">文件上传: ' + j.upload_progress + '%</span>' +
        '<span class="js-sec">服务端校验: ' + j.security_progress + '%</span>' +
        '</div></div>' +
        (j.resource_id ? '<div class="small-note">资源 ID: <code>' + esc(j.resource_id) + '</code></div>' : '') +
        (j.error ? '<div class="small-note" style="color:var(--err)">' + esc(j.error) + '</div>' : '') +
        '</div></div>' +
        (openLog ? '<div class="log-box" id="logbox-' + esc(j.job_id) + '">' + esc(logsText || "暂无日志") + '</div>' : '') +
        '</div>';
    }).join("");
    state.jobs.forEach(j => hydrateJobThumb(j.job_id, j.image_path));
  }

  window.__toggleLog = async function(jobId) {
    state.expandedLogs[jobId] = !state.expandedLogs[jobId];
    renderJobs();
    if (state.expandedLogs[jobId]) {
      try {
        const lines = await ipcCall("get_job_logs", { job_id: jobId });
        if (Array.isArray(lines) && lines.length) {
          state.jobLogs[jobId] = lines;
          const box = document.getElementById("logbox-" + jobId);
          if (box) {
            box.textContent = lines.join("\n");
            box.scrollTop = box.scrollHeight;
          }
        }
      } catch (e) {}
    }
  };
  window.__openLogFile = async function(jobId) {
    try { await ipcCall("open_log_file", { job_id: jobId }); }
    catch (e) { toast(e.message, true); }
  };
  window.__cancelJob = function(jobId, btnEl) {
    confirmInline(btnEl, "停止", async () => {
      try { await ipcCall("cancel_job", { job_id: jobId }); toast("已发送停止信号"); } catch (e) { toast(e.message, true); }
    });
  };
  window.__copyText = function(txt) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(txt).then(() => toast("已复制: " + txt)).catch(() => fallbackCopy(txt));
    } else {
      fallbackCopy(txt);
    }
  };
  function fallbackCopy(txt) {
    try {
      const ta = document.createElement("textarea");
      ta.value = txt;
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.appendChild(ta);
      ta.select();
      const ok = document.execCommand("copy");
      document.body.removeChild(ta);
      toast(ok ? ("已复制: " + txt) : "复制失败", !ok);
    } catch (e) {
      toast("复制失败", true);
    }
  }

  function renderCheckpoints() {
    const el = document.getElementById("checkpointsList");
    if (!state.checkpoints.length) { el.innerHTML = '<div class="muted">暂无未完成断点。</div>'; return; }
    el.innerHTML = state.checkpoints.map(cp =>
      '<div class="list-item">' +
      '<div class="row" style="justify-content:space-between">' +
      '<div><b>' + esc(cp.name) + '</b> <span class="pill warn">' + esc(cp.kind + ' · ' + cp.stage) + '</span> <span class="muted"><code>#' + esc(cp.task_id) + '</code></span></div>' +
      '<div class="row">' +
      '<button class="primary" onclick="window.__resumeCp(\'' + esc(cp.task_id) + '\', this)">断点续传</button>' +
      '<button class="danger" onclick="window.__deleteCp(\'' + esc(cp.task_id) + '\', this)">删除</button>' +
      '</div></div>' +
      '<div class="small-note">目标 ID: ' + esc(cp.target_id || "(待生成)") + ' | 源文件: ' + esc(cp.source_path) + '</div>' +
      '</div>'
    ).join("");
  }

  window.__resumeCp = async function(taskId, btnEl) {
    if (btnEl) { btnEl.disabled = true; btnEl.textContent = "恢复中..."; }
    try {
      const job = await ipcCall("resume_checkpoint", { task_id: taskId });
      upsertJob(job);
      toast("已从断点恢复任务：" + job.name);
      await refreshQueue();
    } catch (e) {
      toast(e.message, true);
      if (btnEl) { btnEl.disabled = false; btnEl.textContent = "断点续传"; }
    }
  };
  window.__deleteCp = function(taskId, btnEl) {
    confirmInline(btnEl, "删除", async () => {
      try { await ipcCall("delete_checkpoint", { task_id: taskId }); loadCheckpoints(); toast("断点已删除"); } catch (e) { toast(e.message, true); }
    });
  };

  // Download page
  document.getElementById("btnLoadVrcaList").addEventListener("click", async () => {
    const btn = document.getElementById("btnLoadVrcaList");
    btn.disabled = true; btn.textContent = "加载中...";
    try {
      state.vrcaFiles = await ipcCall("list_vrca_files");
      renderVrcaList();
      if (state.vrcaFiles.length) {
        selectDlPreview(state.vrcaFiles[0].id);
        // Kick off 6-thread background cover prefetch (+ disk cache) immediately
        const prefetchItems = state.vrcaFiles.map(f => ({
          id: f.id,
          url: (f.thumbnail_image_url || "").trim(),
          fallback_url: (f.image_url || "").trim()
        }));
        ipcCall("prefetch_remote_images", { items: prefetchItems }).catch(() => {});
      }
      toast("已加载 " + state.vrcaFiles.length + " 个 VRCA 文件，正在后台并发预载封面...");
    } catch (e) { toast(e.message, true); }
    finally { btn.disabled = false; btn.textContent = "拉取模型列表"; }
  });
  document.getElementById("dlSearch").addEventListener("input", renderVrcaList);
  document.getElementById("btnDlSelectAll").addEventListener("click", () => {
    const boxes = Array.from(document.querySelectorAll(".dl-chk"));
    if (!boxes.length) return;
    const allChecked = boxes.every(b => b.checked);
    boxes.forEach(b => {
      b.checked = !allChecked;
      if (b.checked) state.selectedDlIds.add(b.value);
      else state.selectedDlIds.delete(b.value);
    });
  });
  window.__toggleDlChk = function(id, checked) {
    if (checked) state.selectedDlIds.add(id);
    else state.selectedDlIds.delete(id);
  };
  document.getElementById("btnCopyDlAvatarId").addEventListener("click", () => {
    const f = state.vrcaFiles.find(x => x.id === state.selectedDlId);
    if (f && f.avatar_id) window.__copyText(f.avatar_id);
  });

  let dlPreviewSeq = 0;
  async function selectDlPreview(fileId) {
    const seq = ++dlPreviewSeq;
    state.selectedDlId = fileId;
    document.querySelectorAll("#dlList tbody tr").forEach(tr => {
      tr.classList.toggle("sel", tr.dataset.fileId === fileId);
    });
    const f = state.vrcaFiles.find(x => x.id === fileId);
    if (!f) return;
    const title = f.avatar_name || f.name;
    document.getElementById("dlPrevName").textContent = title;
    document.getElementById("dlPrevMeta").textContent =
      (f.avatar_id || f.id) + " · " + fmtBytes(f.size_bytes) + " · " + (f.release_status || "-");
    const act = document.getElementById("dlPrevActions");
    if (act) act.style.display = f.avatar_id ? "flex" : "none";
    document.getElementById("dlPrevDesc").textContent =
      (f.description && f.description.trim()) ? f.description.trim() : "(该模型未填写简介)";

    const img = document.getElementById("dlPrevImg");
    const loading = document.getElementById("dlPrevLoading");
    const primaryUrl = (f.thumbnail_image_url || "").trim();
    const fallbackUrl = (f.image_url || "").trim();
    const url = primaryUrl || fallbackUrl;
    const cachedUrl = state.remoteImgCache[fileId] || (url && state.remoteImgCache[url]);
    if (cachedUrl) {
      if (loading) loading.classList.remove("show");
      img.src = cachedUrl;
      return;
    }
    // Clear previous model's image immediately so stale artwork never lingers
    img.removeAttribute("src");
    if (loading) loading.classList.add("show");
    try {
      const r = await ipcCall("preview_remote_image", { url, fallback_url: fallbackUrl !== url ? fallbackUrl : "" });
      if (r && r.data_url) {
        state.remoteImgCache[fileId] = r.data_url;
        if (url) state.remoteImgCache[url] = r.data_url;
        const rowImg = document.getElementById("dl-thumb-" + fileId);
        if (rowImg) rowImg.src = r.data_url;
        if (seq === dlPreviewSeq && state.selectedDlId === fileId) {
          img.src = r.data_url;
          if (loading) loading.classList.remove("show");
        }
      }
    } catch (e) {
      if (seq === dlPreviewSeq && loading) loading.classList.remove("show");
    }
  }
  window.__selectDlRow = function(fileId) { selectDlPreview(fileId); };

  function renderVrcaList() {
    const q = document.getElementById("dlSearch").value.trim().toLowerCase();
    const filtered = state.vrcaFiles.filter(f =>
      !q || (f.avatar_name || f.name).toLowerCase().includes(q) ||
      (f.description || "").toLowerCase().includes(q) ||
      (f.avatar_id || "").toLowerCase().includes(q) || (f.id || "").toLowerCase().includes(q)
    );
    const el = document.getElementById("dlList");
    if (!filtered.length) { el.innerHTML = '<div class="muted">没有匹配的模型文件。</div>'; return; }
    el.innerHTML = '<table class="table"><thead><tr><th style="width:26px"></th><th>模型名称 / ID / 简介</th><th style="width:68px;white-space:nowrap">大小</th><th style="width:60px;white-space:nowrap">状态</th><th style="width:116px;white-space:nowrap">更新时间</th></tr></thead><tbody>' +
      filtered.map(f => {
        const descSnip = (f.description || "").trim().replace(/\s+/g, " ").slice(0, 44);
        const selCls = state.selectedDlId === f.id ? ' class="sel"' : '';
        const rawTime = (f.updated_at || f.created_at || "").replace("T", " ").slice(0, 16);
        const idLine = f.avatar_id ? (f.avatar_id + ' · ' + f.id) : f.id;
        const thumbUrl = (f.thumbnail_image_url || f.image_url || "").trim();
        const cachedThumb = state.remoteImgCache[f.id] || (thumbUrl && state.remoteImgCache[thumbUrl]);
        const thumbAttr = cachedThumb ? (' src="' + cachedThumb + '"') : '';
        const chkAttr = state.selectedDlIds.has(f.id) ? ' checked' : '';
        return '<tr' + selCls + ' data-file-id="' + esc(f.id) + '" onclick="window.__selectDlRow(\'' + esc(f.id) + '\')">' +
          '<td onclick="event.stopPropagation()"><input type="checkbox" class="dl-chk" value="' + esc(f.id) + '"' + chkAttr + ' onchange="window.__toggleDlChk(\'' + esc(f.id) + '\', this.checked)" /></td>' +
          '<td style="word-break:break-word"><div class="dl-name-cell">' +
          '<img class="dl-row-thumb" id="dl-thumb-' + esc(f.id) + '"' + thumbAttr + ' alt="" />' +
          '<div style="min-width:0;flex:1"><b>' + esc(f.avatar_name || f.name) + '</b>' +
          (descSnip ? '<div class="small-note" style="color:#a7b5cc">' + esc(descSnip) + '</div>' : '') +
          '<div class="small-note" style="font-family:var(--font-mono);font-size:10.5px">' + esc(idLine) + '</div></div></div></td>' +
          '<td style="white-space:nowrap">' + fmtBytes(f.size_bytes) + '</td>' +
          '<td style="white-space:nowrap"><span class="pill">' + esc(f.release_status || "-") + '</span></td>' +
          '<td class="muted" style="white-space:nowrap;font-family:var(--font-mono);font-size:11px">' + esc(rawTime || "-") + '</td>' +
          '</tr>';
      }).join("") + '</tbody></table>';
  }

  document.getElementById("btnDownloadSelected").addEventListener("click", async () => {
    const ids = Array.from(state.selectedDlIds);
    if (!ids.length) return toast("请先勾选要下载的模型", true);
    const folder = await ipcCall("pick_folder", { title: "选择模型保存目录" });
    if (!folder || !folder.path) return;
    const items = state.vrcaFiles.filter(f => ids.includes(f.id));
    const download_cover = !!document.getElementById("dlWithCover").checked;
    const download_description = !!document.getElementById("dlWithDesc").checked;
    try {
      const r = await ipcCall("download_vrca_batch", {
        target_dir: folder.path,
        items,
        download_cover,
        download_description
      });
      toast("批量下载完成：模型 " + r.downloaded + "/" + r.total + "，封面 " + (r.covers_saved || 0) + "，简介 " + (r.descriptions_saved || 0));
    } catch (e) { toast(e.message, true); }
  });

  // Receipts page
  async function loadReceipts() {
    const q = document.getElementById("rcptSearch").value.trim();
    try {
      state.receipts = await ipcCall("list_receipts", { query: q });
      renderReceipts();
    } catch (e) {}
  }
  document.getElementById("btnLoadReceipts").addEventListener("click", loadReceipts);
  document.getElementById("rcptSearch").addEventListener("input", loadReceipts);

  function renderReceipts() {
    const el = document.getElementById("receiptsList");
    if (!state.receipts.length) { el.innerHTML = '<div class="card muted">暂无上传回执记录。</div>'; return; }
    el.innerHTML = state.receipts.map(r => {
      const diff = r.diff;
      return '<div class="card">' +
        '<div class="row" style="justify-content:space-between">' +
        '<div><b>' + esc(r.name) + '</b> <span class="pill ok">' + esc(r.kind.toUpperCase() + ' · ' + r.platform) + '</span> <span class="muted">' + esc((r.created_at_utc || "").slice(0, 19)) + '</span></div>' +
        '<div class="row"><button onclick="window.__copyText(\'' + esc(r.resource_id) + '\')">复制 ID</button></div>' +
        '</div>' +
        '<div class="kv">' +
        '<div class="k">资源 ID</div><div class="v">' + esc(r.resource_id) + '</div>' +
        '<div class="k">Bundle File ID</div><div class="v">' + esc(r.bundle_file_id) + '</div>' +
        '<div class="k">文件处理状态</div><div class="v">' + esc(r.file_processing_status || "-") + '</div>' +
        '<div class="k">安全分析状态</div><div class="v">' + esc(r.security_analysis) + (r.security_status_code ? ' (HTTP ' + r.security_status_code + ')' : '') + '</div>' +
        '<div class="k">源文件 SHA-256</div><div class="v">' + esc(r.source_sha256) + ' (' + fmtBytes(r.source_size) + ')</div>' +
        '<div class="k">成品包 SHA-256</div><div class="v">' + esc(r.prepared_sha256) + ' (' + fmtBytes(r.prepared_size) + ')</div>' +
        (diff ? '<div class="k">UnityFS 差异摘要</div><div class="v">' + esc(diff.source_compression) + ' -> ' + esc(diff.output_compression) + ' | dirs: ' + diff.source_dir_count + ' -> ' + diff.output_dir_count + ' | ' + esc(diff.cab_summary) + '</div>' : '') +
        '</div></div>';
    }).join("");
  }

  // 4-Language Live Switcher (zh / en / ja / ko)
  const I18N_DICT = {
    "眠川 VRC 热上传": { en: "Mianchuan VRC Uploader", ja: "眠川 VRC アップローダー", ko: "몐촨 VRC 업로더" },
    "v2.0 · Pure Rust 单文件架构": { en: "v2.0 · Pure Rust Single-File", ja: "v2.0 · Pure Rust 単一ファイル", ko: "v2.0 · Pure Rust 단일 파일" },
    "01 模型上传": { en: "01 Avatar Upload", ja: "01 アバター", ko: "01 아바타 업로드" },
    "02 世界上传": { en: "02 World Upload", ja: "02 ワールド", ko: "02 월드 업로드" },
    "03 文件夹扫描": { en: "03 Folder Scan", ja: "03 フォルダスキャン", ko: "03 폴더 스캔" },
    "04 队列 & 断点续传": { en: "04 Queue & Resume", ja: "04 キュー & 再開", ko: "04 대기열 & 이어올리기" },
    "05 模型下载": { en: "05 Avatar Download", ja: "05 ダウンロード", ko: "05 아바타 다운로드" },
    "06 上传回执与历史": { en: "06 Upload Receipts", ja: "06 アップロード履歴", ko: "06 업로드 영수증" },
    "未登录": { en: "Signed Out", ja: "未ログイン", ko: "로그인 안 됨" },
    "已登录": { en: "Signed In", ja: "ログイン中", ko: "로그인됨" },
    "VRChat 用户名 / 邮箱": { en: "VRChat Username / Email", ja: "VRChat ユーザー名 / メール", ko: "VRChat 아이디 / 이메일" },
    "密码": { en: "Password", ja: "パスワード", ko: "비밀번호" },
    "登录 VRChat": { en: "Sign In to VRChat", ja: "VRChat にログイン", ko: "VRChat 로그인" },
    "登录中...": { en: "Signing in...", ja: "ログイン中...", ko: "로그인 중..." },
    "请输入 2FA 验证码": { en: "Enter 2FA code", ja: "2FA コードを入力", ko: "2FA 인증 코드 입력" },
    "请输入邮箱一次性验证码 (Email OTP)": { en: "Enter Email OTP code", ja: "メール OTP コードを入力", ko: "이메일 OTP 코드 입력" },
    "请输入验证器 6 位动态码 (TOTP)": { en: "Enter 6-digit TOTP code", ja: "6桁の TOTP コードを入力", ko: "6자리 TOTP 코드 입력" },
    "6位验证码": { en: "6-digit code", ja: "6桁コード", ko: "6자리 코드" },
    "验证": { en: "Verify", ja: "認証", ko: "인증" },
    "返回": { en: "Back", ja: "戻る", ko: "뒤로" },
    "校验会话": { en: "Verify Session", ja: "セッション確認", ko: "세션 확인" },
    "退出": { en: "Sign Out", ja: "ログアウト", ko: "로그아웃" },
    "日志目录": { en: "Logs", ja: "ログ", ko: "로그 폴더" },
    "回执目录": { en: "Receipts", ja: "履歴", ko: "영수증 폴더" },
    "01 模型上传 (.vrca)": { en: "01 Avatar Upload (.vrca)", ja: "01 アバターアップロード (.vrca)", ko: "01 아바타 업로드 (.vrca)" },
    "原始文件全程只读；锁定单流原生 LZMA (dict=2MiB) 重打包，改写后自动复检并执行服务器安全分析与失败回滚。": {
      en: "Source files stay read-only. Repacks with single-stream native LZMA (dict=2MiB), re-verifies, polls server security analysis, and auto-rolls back on failure.",
      ja: "元ファイルは読み取り専用。ネイティブ単一ストリーム LZMA (dict=2MiB) で再パックし、事前再検証・サーバー解析・失敗時自動ロールバックを行います。",
      ko: "원본 파일은 읽기 전용으로 유지됩니다. 단일 스트림 네이티브 LZMA(dict=2MiB)로 리팩 후 재검증, 서버 보안 분석 및 실패 시 자동 롤백을 수행합니다."
    },
    "VRCA 文件路径 *": { en: "VRCA File Path *", ja: "VRCA ファイルパス *", ko: "VRCA 파일 경로 *" },
    "选择 .vrca 文件...": { en: "Select a .vrca file...", ja: ".vrca ファイルを選択...", ko: ".vrca 파일 선택..." },
    "浏览": { en: "Browse", ja: "参照", ko: "찾아보기" },
    "快速预检": { en: "Preflight", ja: "事前チェック", ko: "사전 검사" },
    "预检中...": { en: "Checking...", ja: "チェック中...", ko: "검사 중..." },
    "模型名称": { en: "Avatar Name", ja: "アバター名", ko: "아바타 이름" },
    "留空默认使用文件名": { en: "Leave blank to use file name", ja: "空欄時はファイル名を使用", ko: "비워두면 파일 이름 사용" },
    "可见范围": { en: "Release Status", ja: "公開範囲", ko: "공개 범위" },
    "Private (仅自己可见)": { en: "Private (Only Me)", ja: "Private (非公開)", ko: "Private (비공개)" },
    "Public (公开)": { en: "Public", ja: "Public (公開)", ko: "Public (공개)" },
    "Private (私有)": { en: "Private", ja: "Private (非公開)", ko: "Private (비공개)" },
    "模型简介": { en: "Description", ja: "説明文", ko: "아바타 설명" },
    "可选": { en: "Optional", ja: "任意", ko: "선택 사항" },
    "封面图片 (PNG/JPG/WebP，<= 3 MiB；留空自动使用内置默认封面)": {
      en: "Cover Image (PNG/JPG/WebP, <= 3 MiB; blank uses built-in neutral cover)",
      ja: "カバー画像 (PNG/JPG/WebP、3 MiB 以下；空欄時は内蔵デフォルト画像)",
      ko: "커버 이미지 (PNG/JPG/WebP, <= 3 MiB; 비워두면 기본 커버 사용)"
    },
    "内置默认封面": { en: "Default Cover", ja: "デフォルト画像", ko: "기본 커버" },
    "留空使用默认封面": { en: "Leave blank for default cover", ja: "空欄時はデフォルト画像を使用", ko: "비워두면 기본 커버 사용" },
    "选择封面": { en: "Pick Cover", ja: "画像を選択", ko: "커버 선택" },
    "清空": { en: "Clear", ja: "クリア", ko: "지우기" },
    "上传时将直接显示此封面，队列卡片也会同步展示缩略图。": {
      en: "This cover will be uploaded and displayed as a thumbnail on queue cards.",
      ja: "このカバー画像がアップロードされ、キューカードにもサムネイル表示されます。",
      ko: "이 커버가 업로드되며 대기열 카드에도 썸네일로 표시됩니다."
    },
    "开始上传模型": { en: "Start Avatar Upload", ja: "アバターをアップロード", ko: "아바타 업로드 시작" },
    "预检报告": { en: "Preflight Report", ja: "事前チェック結果", ko: "사전 검사 보고서" },
    "02 世界上传 (.vrcw)": { en: "02 World Upload (.vrcw)", ja: "02 ワールドアップロード (.vrcw)", ko: "02 월드 업로드 (.vrcw)" },
    "支持 PC / Quest 单平台或双平台热上传与断点续传；严格保留 Udon 代码签名边界（仅读取原包 VRCF 或用户提供的官方签名文件）。": {
      en: "Supports PC / Quest single or dual-platform upload with checkpoints. Respects Udon Code Signing (only passes VRCF or official signature .txt).",
      ja: "PC / Quest 単一・両対応のアップロードとレジュームに対応。Udon コード署名境界を厳守します。",
      ko: "PC / Quest 단일 및 듀얼 업로드와 이어올리기를 지원하며 Udon 코드 서명 경계를 준수합니다."
    },
    "PC 世界文件 (.vrcw)": { en: "PC World File (.vrcw)", ja: "PC ワールド (.vrcw)", ko: "PC 월드 파일 (.vrcw)" },
    "选择 PC .vrcw 文件...": { en: "Select PC .vrcw file...", ja: "PC .vrcw ファイルを選択...", ko: "PC .vrcw 파일 선택..." },
    "探测信息": { en: "Probe", ja: "情報検出", ko: "정보 확인" },
    "探测中...": { en: "Probing...", ja: "検出中...", ko: "확인 중..." },
    "Quest / Android 世界文件 (.vrcw，可选)": { en: "Quest / Android World (.vrcw, optional)", ja: "Quest / Android ワールド (.vrcw、任意)", ko: "Quest / Android 월드 (.vrcw, 선택)" },
    "可选：选择 Quest .vrcw 文件...": { en: "Optional: Select Quest .vrcw...", ja: "任意：Quest .vrcw を選択...", ko: "선택: Quest .vrcw 선택..." },
    "世界名称": { en: "World Name", ja: "ワールド名", ko: "월드 이름" },
    "留空使用文件名或已有世界名称": { en: "Leave blank to use file or existing world name", ja: "空欄時はファイル名または既存名を使用", ko: "비워두면 파일명 또는 기존 월드명 사용" },
    "目标 World ID (留空则新建世界；填写已有 wrld_UUID 则更新该世界)": {
      en: "Target World ID (blank = new world; existing wrld_UUID = update)",
      ja: "対象 World ID (空欄＝新規作成、既存 wrld_UUID＝更新)",
      ko: "대상 World ID (비워두면 새로 생성, 기존 wrld_UUID 입력 시 업데이트)"
    },
    "例如 wrld_xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx（留空新建）": {
      en: "e.g. wrld_xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx (blank for new)",
      ja: "例: wrld_xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx（空欄で新規）",
      ko: "예: wrld_xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx (비워두면 새로 생성)"
    },
    "PC 外部 worldSignature (.txt，仅更新已有世界可用)": { en: "PC worldSignature (.txt, updates only)", ja: "PC 外部 worldSignature (.txt、更新時のみ)", ko: "PC 외부 worldSignature (.txt, 업데이트 전용)" },
    "Quest 外部 worldSignature (.txt，仅更新已有世界可用)": { en: "Quest worldSignature (.txt, updates only)", ja: "Quest 外部 worldSignature (.txt、更新時のみ)", ko: "Quest 외부 worldSignature (.txt, 업데이트 전용)" },
    "可选：外部官方签名 .txt": { en: "Optional: official signature .txt", ja: "任意：公式署名 .txt", ko: "선택: 공식 서명 .txt" },
    "选择": { en: "Pick", ja: "選択", ko: "선택" },
    "世界简介": { en: "World Description", ja: "ワールド説明", ko: "월드 설명" },
    "世界封面 (留空使用默认封面)": { en: "World Cover (blank = default cover)", ja: "ワールドカバー (空欄＝デフォルト)", ko: "월드 커버 (비워두면 기본 커버)" },
    "新建世界或未指定已有封面时使用此图，队列卡片同步展示缩略图。": {
      en: "Used for new worlds or when updating without an existing cover.",
      ja: "新規ワールドまたは既存カバー未指定時に使用されます。",
      ko: "새 월드 생성 또는 기존 커버 미지정 시 사용됩니다."
    },
    "开始上传世界": { en: "Start World Upload", ja: "ワールドをアップロード", ko: "월드 업로드 시작" },
    "世界包探测结果": { en: "World Probe Result", ja: "ワールド検出結果", ko: "월드 감지 결과" },
    "03 文件夹扫描": { en: "03 Folder Scan", ja: "03 フォルダスキャン", ko: "03 폴더 스캔" },
    "递归扫描目录内的 .vrca / .vrcw，自动配对同目录 PC + Quest 世界包、封面与简介文件。": {
      en: "Recursively scans .vrca / .vrcw and auto-pairs PC + Quest worlds, covers, and description files.",
      ja: "フォルダ内の .vrca / .vrcw を再帰スキャンし、PC + Quest ワールド・カバー・説明文を自動ペアリングします。",
      ko: "폴더 내 .vrca / .vrcw를 재귀 스캔하여 PC + Quest 월드, 커버 및 설명 파일을 자동 매칭합니다."
    },
    "选择待扫描目录...": { en: "Select folder to scan...", ja: "スキャンするフォルダを選択...", ko: "스캔할 폴더 선택..." },
    "选择目录": { en: "Pick Folder", ja: "フォルダ選択", ko: "폴더 선택" },
    "开始扫描": { en: "Start Scan", ja: "スキャン開始", ko: "스캔 시작" },
    "尚未扫描。": { en: "Not scanned yet.", ja: "まだスキャンしていません。", ko: "아직 스캔하지 않았습니다." },
    "未发现 .vrca / .vrcw 文件。": { en: "No .vrca / .vrcw files found.", ja: ".vrca / .vrcw ファイルが見つかりません。", ko: ".vrca / .vrcw 파일을 찾을 수 없습니다." },
    "载入表单": { en: "Load to Form", ja: "フォームへ読込", ko: "폼에 불러오기" },
    "04 上传队列 & 断点续传": { en: "04 Upload Queue & Resume", ja: "04 アップロードキュー & レジューム", ko: "04 업로드 대기열 & 이어올리기" },
    "实时展示三阶段结构化进度与完整日志；中断或失败的世界任务可从断点恢复，跳过已完成的本地重打包或文件上传。": {
      en: "Live 3-stage progress and full logs. Interrupted or failed jobs can resume from checkpoints, skipping already completed steps.",
      ja: "3段階の進捗と完全なログをリアルタイム表示。失敗・中断したタスクはチェックポイントから再開できます。",
      ko: "3단계 실시간 진행률과 전체 로그를 표시합니다. 중단되거나 실패한 작업은 체크포인트에서 이어올릴 수 있습니다."
    },
    "任务列表": { en: "Tasks", ja: "タスク一覧", ko: "작업 목록" },
    "清理已结束": { en: "Clear Finished", ja: "完了済みを消去", ko: "완료 항목 정리" },
    "刷新状态": { en: "Refresh", ja: "更新", ko: "새로고침" },
    "当前没有任务。": { en: "No tasks yet.", ja: "タスクはありません。", ko: "현재 작업이 없습니다." },
    "可恢复断点 (_runtime/checkpoints)": { en: "Resumable Checkpoints (_runtime/checkpoints)", ja: "再開可能なチェックポイント (_runtime/checkpoints)", ko: "복구 가능한 체크포인트 (_runtime/checkpoints)" },
    "仅显示已失败、已停止或上次意外中断的任务断点；正在运行中的任务不会出现在这里。": {
      en: "Only failed, stopped, or interrupted jobs appear here. Active running jobs are hidden.",
      ja: "失敗・停止・中断したタスクのみ表示されます。実行中のタスクはここには表示されません。",
      ko: "실패, 중지 또는 중단된 작업만 표시됩니다. 실행 중인 작업은 여기에 나타나지 않습니다."
    },
    "暂无未完成断点。": { en: "No resumable checkpoints.", ja: "未完了のチェックポイントはありません。", ko: "복구 가능한 체크포인트가 없습니다." },
    "运行中": { en: "Running", ja: "実行中", ko: "실행 중" },
    "已完成": { en: "Completed", ja: "完了", ko: "완료됨" },
    "已停止": { en: "Stopped", ja: "停止済み", ko: "중지됨" },
    "失败": { en: "Failed", ja: "失敗", ko: "실패" },
    "停止": { en: "Stop", ja: "停止", ko: "중지" },
    "查看日志": { en: "View Log", ja: "ログ表示", ko: "로그 보기" },
    "隐藏日志": { en: "Hide Log", ja: "ログを隠す", ko: "로그 숨기기" },
    "记事本打开": { en: "Open in Notepad", ja: "メモ帳で開く", ko: "메모장으로 열기" },
    "复制 ID": { en: "Copy ID", ja: "ID をコピー", ko: "ID 복사" },
    "断点续传": { en: "Resume", ja: "再開", ko: "이어올리기" },
    "恢复中...": { en: "Resuming...", ja: "再開中...", ko: "복구 중..." },
    "删除": { en: "Delete", ja: "削除", ko: "삭제" },
    "准备中": { en: "Preparing", ja: "準備中", ko: "준비 중" },
    "核对登录状态": { en: "Checking login", ja: "ログイン確認中", ko: "로그인 확인 중" },
    "源文件安全预检": { en: "Source preflight", ja: "元ファイル事前チェック", ko: "원본 사전 검사" },
    "预留 Avatar ID": { en: "Reserving Avatar ID", ja: "Avatar ID 予約中", ko: "Avatar ID 예약 중" },
    "本地改写 Blueprint/CAB + LZMA 重打包": { en: "Patching Blueprint/CAB + LZMA Repack", ja: "Blueprint/CAB 書換 + LZMA 再パック", ko: "Blueprint/CAB 패치 + LZMA 리팩" },
    "成品包复检": { en: "Verifying output bundle", ja: "出力パッケージ再検証", ko: "결과 패키지 재검증" },
    "上传 Avatar Bundle": { en: "Uploading Avatar Bundle", ja: "アバター本体をアップロード中", ko: "아바타 번들 업로드 중" },
    "上传模型封面": { en: "Uploading Avatar Cover", ja: "カバー画像をアップロード中", ko: "아바타 커버 업로드 중" },
    "上传世界封面": { en: "Uploading World Cover", ja: "ワールドカバーをアップロード中", ko: "월드 커버 업로드 중" },
    "提交 Avatar 元数据": { en: "Submitting Avatar Metadata", ja: "メタデータ送信中", ko: "아바타 메타데이터 제출 중" },
    "等待 VRChat 服务器安全分析": { en: "Waiting for VRChat Security Analysis", ja: "VRChat セキュリティ解析待機中", ko: "VRChat 보안 분석 대기 중" },
    "上传完成，安全分析通过": { en: "Upload Complete & Verified", ja: "アップロード完了・解析通過", ko: "업로드 완료 및 보안 검증 통과" },
    "世界上传完成": { en: "World Upload Complete", ja: "ワールドアップロード完了", ko: "월드 업로드 완료" },
    "上传失败": { en: "Upload Failed", ja: "アップロード失敗", ko: "업로드 실패" },
    "05 我的模型下载": { en: "05 My Avatars Download", ja: "05 アバターダウンロード", ko: "05 내 아바타 다운로드" },
    "拉取当前登录账号下已上传的 VRCA 文件列表，点击任意行可预览封面与简介，支持同时导出模型、封面图片与简介文本。": {
      en: "Fetch uploaded VRCA files on your account. Click any row to preview cover & description, and batch export .vrca + cover + description.",
      ja: "アカウントにアップロード済みの VRCA 一覧を取得します。行をクリックしてカバーと説明を確認し、一括保存できます。",
      ko: "계정에 업로드된 VRCA 목록을 불러옵니다. 행을 클릭해 커버와 설명을 미리 보고 .vrca + 커버 + 설명을 일괄 저장할 수 있습니다."
    },
    "搜索模型名称 / 简介 / Avatar ID / File ID...": {
      en: "Search name / description / Avatar ID / File ID...",
      ja: "名前 / 説明 / Avatar ID / File ID で検索...",
      ko: "이름 / 설명 / Avatar ID / File ID 검색..."
    },
    "拉取模型列表": { en: "Fetch Avatars", ja: "一覧を取得", ko: "목록 불러오기" },
    "加载中...": { en: "Loading...", ja: "読込中...", ko: "불러오는 중..." },
    "全选": { en: "Select All", ja: "全選択", ko: "전체 선택" },
    "下载所选模型": { en: "Download Selected", ja: "選択を保存", ko: "선택 항목 다운로드" },
    "同时下载封面图片 (cover.png/jpg)": { en: "Also save cover image (cover.png/jpg)", ja: "カバー画像も保存 (cover.png/jpg)", ko: "커버 이미지 함께 저장 (cover.png/jpg)" },
    "同时保存模型简介 (简介.txt，非空时写入)": { en: "Also save description (简介.txt if non-empty)", ja: "説明文も保存 (空でない場合のみ)", ko: "설명 함께 저장 (비어있지 않을 때)" },
    "请点击“拉取模型列表”。": { en: "Click \"Fetch Avatars\" to load your list.", ja: "「一覧を取得」をクリックしてください。", ko: "\"목록 불러오기\"를 클릭하세요." },
    "封面加载中...": { en: "Loading cover...", ja: "カバー読込中...", ko: "커버 로딩 중..." },
    "未选择模型": { en: "No Avatar Selected", ja: "アバター未選択", ko: "선택된 아바타 없음" },
    "点击左侧列表中的模型查看封面与简介。": { en: "Click a row on the left to preview cover & description.", ja: "左の一覧をクリックするとカバーと説明を表示します。", ko: "왼쪽 목록을 클릭하면 커버와 설명을 미리 볼 수 있습니다." },
    "复制 Avatar ID": { en: "Copy Avatar ID", ja: "Avatar ID をコピー", ko: "Avatar ID 복사" },
    "暂无简介": { en: "No description", ja: "説明なし", ko: "설명 없음" },
    "(该模型未填写简介)": { en: "(No description)", ja: "(説明文はありません)", ko: "(설명이 없습니다)" },
    "模型名称 / ID / 简介": { en: "Avatar / ID / Description", ja: "アバター / ID / 説明", ko: "아바타 / ID / 설명" },
    "大小": { en: "Size", ja: "サイズ", ko: "크기" },
    "状态": { en: "Status", ja: "状態", ko: "상태" },
    "更新时间": { en: "Updated", ja: "更新日時", ko: "업데이트" },
    "没有匹配的模型文件。": { en: "No matching avatar files.", ja: "一致するアバターがありません。", ko: "일치하는 아바타가 없습니다." },
    "每次成功上传都会生成结构化 JSON 回执（含源文件与成品包 SHA-256、UnityFS 差异摘要、分层服务端状态）。": {
      en: "Every successful upload writes a structured JSON receipt with source/output SHA-256, UnityFS diff summary, and server status.",
      ja: "アップロード成功ごとに SHA-256・UnityFS 差分・サーバー解析結果を含む JSON レシートを保存します。",
      ko: "업로드가 완료될 때마다 원본/결과 SHA-256, UnityFS 변경 요약 및 서버 상태를 JSON 영수증으로 저장합니다."
    },
    "按名称、avtr_/wrld_ ID 或平台搜索...": { en: "Search by name, avtr_/wrld_ ID, or platform...", ja: "名前・avtr_/wrld_ ID・プラットフォームで検索...", ko: "이름, avtr_/wrld_ ID 또는 플랫폼 검색..." },
    "刷新回执": { en: "Refresh Receipts", ja: "履歴を更新", ko: "영수증 새로고침" },
    "暂无上传回执。": { en: "No upload receipts yet.", ja: "アップロード履歴はありません。", ko: "업로드 영수증이 없습니다." },
    "暂无上传回执记录。": { en: "No upload receipts yet.", ja: "アップロード履歴はありません。", ko: "업로드 영수증이 없습니다." },
    "资源 ID": { en: "Resource ID", ja: "リソース ID", ko: "리소스 ID" },
    "文件处理状态": { en: "File Processing", ja: "ファイル処理状態", ko: "파일 처리 상태" },
    "安全分析状态": { en: "Security Analysis", ja: "セキュリティ解析", ko: "보안 분석 상태" },
    "源文件 SHA-256": { en: "Source SHA-256", ja: "元ファイル SHA-256", ko: "원본 SHA-256" },
    "成品包 SHA-256": { en: "Output SHA-256", ja: "出力パッケージ SHA-256", ko: "출력 SHA-256" },
    "UnityFS 差异摘要": { en: "UnityFS Diff", ja: "UnityFS 差分", ko: "UnityFS 변경 요약" },
    "模型上传": { en: "Avatar Upload", ja: "アバター書込", ko: "아바타 업로드" },
    "世界上传": { en: "World Upload", ja: "ワールド書込", ko: "월드 업로드" },
    "文件夹扫描": { en: "Folder Scan", ja: "フォルダスキャン", ko: "폴더 스캔" },
    "上传队列": { en: "Upload Queue", ja: "アップロードキュー", ko: "업로드 대기열" },
    "模型下载": { en: "Avatar Download", ja: "アバター取得", ko: "아바타 다운로드" },
    "上传回执": { en: "Receipts", ja: "履歴・領収", ko: "업로드 영수증" },
    "模型上传 (.vrca)": { en: "Avatar Upload (.vrca)", ja: "アバターアップロード (.vrca)", ko: "아바타 업로드 (.vrca)" },
    "世界上传 (.vrcw)": { en: "World Upload (.vrcw)", ja: "ワールドアップロード (.vrcw)", ko: "월드 업로드 (.vrcw)" },
    "上传队列与断点续传": { en: "Queue & Resume", ja: "キューとレジューム", ko: "대기열 및 이어받기" },
    "我的模型下载": { en: "My Avatars Download", ja: "マイアバター取得", ko: "내 아바타 다운로드" },
    "上传回执与历史": { en: "Upload Receipts & History", ja: "アップロード履歴", ko: "업로드 영수증 및 기록" },
    "全部加入队列": { en: "Queue All", ja: "すべてキューに追加", ko: "모두 대기열에 추가" },
    "加入队列": { en: "Queue", ja: "キューに追加", ko: "대기열 추가" },
    "查看队列": { en: "Open Queue", ja: "キューを見る", ko: "대기열 보기" },
    "确认？": { en: "Confirm?", ja: "確認？", ko: "확인?" },
    "松开鼠标载入 .vrca / .vrcw / 封面或文件夹": {
      en: "Drop .vrca / .vrcw / cover image or folder",
      ja: ".vrca / .vrcw / カバー画像またはフォルダをドロップ",
      ko: ".vrca / .vrcw / 커버 이미지 또는 폴더를 놓으세요"
    },
    "选择待扫描目录，或直接拖入文件夹...": {
      en: "Select a folder to scan, or drop a folder here...",
      ja: "スキャンするフォルダを選択またはドロップ...",
      ko: "스캔할 폴더를 선택하거나 드롭하세요..."
    },
    "已载入：": { en: "Loaded: ", ja: "読込完了: ", ko: "로드됨: " },
    "已载入封面：": { en: "Loaded cover: ", ja: "カバー読込: ", ko: "커버 로드됨: " }
  };

  const I18N_PREFIXES = [
    ["本地处理:", { en: "Local:", ja: "ローカル:", ko: "로컬 처리:" }],
    ["文件上传:", { en: "Upload:", ja: "アップロード:", ko: "업로드:" }],
    ["服务端校验:", { en: "Security:", ja: "サーバー検証:", ko: "보안 검증:" }],
    ["总进度:", { en: "Total:", ja: "合計:", ko: "전체:" }],
    ["任务编号:", { en: "Job:", ja: "タスク:", ko: "작업 번호:" }],
    ["模型 · ", { en: "Avatar · ", ja: "アバター · ", ko: "아바타 · " }],
    ["世界 · ", { en: "World · ", ja: "ワールド · ", ko: "월드 · " }],
    ["开始:", { en: "Start:", ja: "開始:", ko: "시작:" }],
    ["结束:", { en: "End:", ja: "終了:", ko: "종료:" }],
    ["资源 ID:", { en: "ID:", ja: "ID:", ko: "리소스 ID:" }],
    ["扫描结果 (", { en: "Scan Results (", ja: "スキャン結果 (", ko: "스캔 결과 (" }],
    ["目标 ID:", { en: "Target ID:", ja: "対象 ID:", ko: "대상 ID:" }],
    ["源文件:", { en: "Source:", ja: "元ファイル:", ko: "원본:" }],
    ["封面:", { en: "Cover:", ja: "カバー:", ko: "커버:" }],
    ["上传世界 Bundle", { en: "Uploading World Bundle", ja: "ワールド本体をアップロード中", ko: "월드 번들 업로드 중" }],
    ["本地改写世界包", { en: "Patching World Bundle", ja: "ワールドをローカル書換中", ko: "월드 번들 패치 중" }]
  ];

  function detectLang() {
    try {
      const saved = localStorage.getItem("vrc_tools_lang") || localStorage.getItem("mc_lang");
      if (saved && ["zh", "en", "ja", "ko"].includes(saved)) return saved;
    } catch (e) {}
    const nav = (navigator.language || "zh").toLowerCase();
    if (nav.startsWith("en")) return "en";
    if (nav.startsWith("ja")) return "ja";
    if (nav.startsWith("ko")) return "ko";
    return "zh";
  }

  let currentLang = detectLang();
  let translatingDom = false;

  function translateText(raw) {
    if (!raw || currentLang === "zh") return raw;
    const trimmed = raw.trim();
    if (!trimmed) return raw;
    const exact = I18N_DICT[trimmed];
    if (exact && exact[currentLang]) {
      return raw.replace(trimmed, exact[currentLang]);
    }
    let out = raw;
    let changed = false;
    for (const [prefix, map] of I18N_PREFIXES) {
      if (out.includes(prefix) && map[currentLang]) {
        out = out.split(prefix).join(map[currentLang]);
        changed = true;
      }
    }
    return changed ? out : raw;
  }

  function applyDomI18n(root) {
    if (!root) return;
    translatingDom = true;
    try {
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
      let node;
      while ((node = walker.nextNode())) {
        const parent = node.parentElement;
        if (!parent) continue;
        const tag = parent.tagName;
        if (tag === "SCRIPT" || tag === "STYLE" || tag === "CODE") continue;
        if (parent.closest && (parent.closest("#langBar") || parent.closest(".log-box"))) continue;
        if (node._zhText === undefined || (node._trVal !== undefined && node.nodeValue !== node._trVal && node.nodeValue !== node._zhText)) {
          node._zhText = node.nodeValue;
        }
        const nextVal = currentLang === "zh" ? node._zhText : translateText(node._zhText);
        node._trVal = nextVal;
        if (node.nodeValue !== nextVal) node.nodeValue = nextVal;
      }
      const inputs = root.querySelectorAll ? root.querySelectorAll("input[placeholder], textarea[placeholder]") : [];
      inputs.forEach(el => {
        if (el._zhPh === undefined) el._zhPh = el.getAttribute("placeholder") || "";
        const nextPh = currentLang === "zh" ? el._zhPh : translateText(el._zhPh);
        if (el.getAttribute("placeholder") !== nextPh) el.setAttribute("placeholder", nextPh);
      });
    } finally {
      translatingDom = false;
    }
  }

  function setLanguage(lang) {
    if (!["zh", "en", "ja", "ko"].includes(lang)) return;
    currentLang = lang;
    try { localStorage.setItem("vrc_tools_lang", lang); } catch (e) {}
    document.querySelectorAll("#langBar .lang-btn").forEach(b => {
      b.classList.toggle("active", b.dataset.lang === lang);
    });
    document.documentElement.lang = lang === "zh" ? "zh-CN" : lang;
    applyDomI18n(document.body);
  }

  document.querySelectorAll("#langBar .lang-btn").forEach(btn => {
    btn.addEventListener("click", () => setLanguage(btn.dataset.lang));
  });

  let i18nScheduled = false;
  const i18nObserver = new MutationObserver(() => {
    if (translatingDom || currentLang === "zh" || i18nScheduled) return;
    i18nScheduled = true;
    Promise.resolve().then(() => {
      i18nScheduled = false;
      if (!translatingDom && currentLang !== "zh") {
        // Refresh cached _zhText for newly inserted nodes, then translate
        applyDomI18n(document.body);
      }
    });
  });
  i18nObserver.observe(document.body, { childList: true, subtree: true, characterData: true });

  initAuth();
  refreshQueue();
  refreshFormCover("avCover", "avCoverImg", "avCoverCap");
  refreshFormCover("wCover", "wCoverImg", "wCoverCap");
  loadLocalCoverData("").then(r => {
    const img = document.getElementById("dlPrevImg");
    if (img && !img.src && r && r.data_url) img.src = r.data_url;
  }).catch(() => {});
  setLanguage(currentLang);
})();
</script>
</body>
</html>
"##;

