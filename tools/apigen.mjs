// Writes `lib/roblox_api.rs` from Roblox's API dump.
//
//   node tools/apigen.mjs API-Dump.json > lib/roblox_api.rs
//
// The dump doesn't say which instances may be missing or what a list holds, so
// that is written down here. What can't be typed is left out, and counted.

import { readFileSync } from "node:fs";

const dump = JSON.parse(readFileSync(process.argv[2], "utf8"));
const classes = new Map(dump.Classes.map((c) => [c.Name, c]));

const KEYWORDS = new Set(
  ("as async await break const continue crate dyn else enum extern false fn for gen if impl in let loop match mod move " +
    "mut pub ref return self static struct super trait true type union unsafe use where while abstract become box do " +
    "final macro override priv typeof unsized virtual yield try").split(" "),
);

/** Written by hand in `lib/roblox.rs`. */
const BY_HAND = new Set(
  `Object.IsA Object.GetPropertyChangedSignal Object.Changed Instance.Clone Instance.Parent
  Instance.FindFirstChild Instance.FindFirstChildOfClass Instance.FindFirstChildWhichIsA
  Instance.FindFirstAncestor Instance.FindFirstAncestorOfClass Instance.FindFirstAncestorWhichIsA
  Instance.FindFirstDescendant Instance.WaitForChild Instance.GetAttribute Instance.SetAttribute
  Instance.GetAttributes Instance.GetAttributeChangedSignal
  RemoteEvent.FireAllClients RemoteEvent.FireClient RemoteEvent.FireServer
  RemoteEvent.OnClientEvent RemoteEvent.OnServerEvent
  UnreliableRemoteEvent.FireAllClients UnreliableRemoteEvent.FireClient UnreliableRemoteEvent.FireServer
  UnreliableRemoteEvent.OnClientEvent UnreliableRemoteEvent.OnServerEvent
  BindableEvent.Fire BindableEvent.Event BindableFunction.Invoke BindableFunction.OnInvoke
  RemoteFunction.InvokeClient RemoteFunction.InvokeServer RemoteFunction.OnClientInvoke RemoteFunction.OnServerInvoke
  GlobalDataStore.GetAsync GlobalDataStore.SetAsync GlobalDataStore.UpdateAsync GlobalDataStore.RemoveAsync
  GlobalDataStore.IncrementAsync
  HttpService.JSONEncode HttpService.JSONDecode
  CollectionService.GetInstanceAddedSignal CollectionService.GetInstanceRemovedSignal
  ContextActionService.BindAction ContextActionService.BindActionAtPriority
  RunService.BindToRenderStep MarketplaceService.ProcessReceipt DataModel.BindToClose
  DataModel.Workspace DataModel.RunService ServiceProvider.GetService ServiceProvider.FindService
  Players.LocalPlayer MessagingService.PublishAsync MessagingService.SubscribeAsync
  Humanoid.Touched TextChatService.OnIncomingMessage`.split(/\s+/),
);

/** A result that is better than the dump's. */
const TYPES = {
  "Players.GetPlayers": "Vec<Player>",
  "Team.GetPlayers": "Vec<Player>",
  "Teams.GetTeams": "Vec<Team>",
  "Instance.GetTags": "Vec<String>",
  "CollectionService.GetTags": "Vec<String>",
  "CollectionService.GetAllTags": "Vec<String>",
  "Animator.GetPlayingAnimationTracks": "Vec<AnimationTrack>",
  "Humanoid.GetAccessories": "Vec<Accessory>",
  "Path.GetWaypoints": "Vec<PathWaypoint>",
  "BasePart.GetTouchingParts": "Vec<BasePart>",
  "BasePart.GetConnectedParts": "Vec<BasePart>",
  "WorldRoot.GetPartBoundsInBox": "Vec<BasePart>",
  "WorldRoot.GetPartBoundsInRadius": "Vec<BasePart>",
  "WorldRoot.GetPartsInPart": "Vec<BasePart>",
  "Camera.GetPartsObscuringTarget": "Vec<BasePart>",
  "Model.GetPersistentPlayers": "Vec<Player>",
  "BasePlayerGui.GetGuiObjectsAtPosition": "Vec<GuiObject>",
  "LayerCollector.GetGuiObjectsAtPosition": "Vec<GuiObject>",
  "UserInputService.GetKeysPressed": "Vec<InputObject>",
  "UserInputService.GetMouseButtonsPressed": "Vec<InputObject>",
  "UserInputService.GetGamepadState": "Vec<InputObject>",
  "UserInputService.GetConnectedGamepads": "Vec<Enum::UserInputType>",
  "UserInputService.GetNavigationGamepads": "Vec<Enum::UserInputType>",
  "UserInputService.GetSupportedGamepadKeyCodes": "Vec<Enum::KeyCode>",
  "Keyframe.GetPoses": "Vec<PoseBase>",
  "KeyframeSequence.GetKeyframes": "Vec<Keyframe>",
  "Model.GetBoundingBox": "(CFrame, Vector3)",
  "GuiService.GetGuiInset": "(Vector2, Vector2)",
  "Camera.WorldToScreenPoint": "(Vector3, bool)",
  "Camera.WorldToViewportPoint": "(Vector3, bool)",
  "Players.GetUserThumbnailAsync": "(String, bool)",
  "PhysicsService.GetRegisteredCollisionGroups": "Vec<Dictionary>",
  "GroupService.GetGroupsAsync": "Vec<Dictionary>",
  "Player.GetFriendsOnlineAsync": "Vec<Dictionary>",
  "MemoryStoreSortedMap.GetRangeAsync": "Vec<Dictionary>",
  "Pages.GetCurrentPage": "Vec<Dictionary>",
  "LogService.GetLogHistory": "Vec<Dictionary>",
};

/** Methods that give an instance which may be missing. */
const MAY_MISS = new RegExp(
  "^(" +
    [
      "Instance.GetActor",
      ".*\\.GetAppliedInstance",
      "AnimationTrack.GetTargetInstance",
      "Animator.GetTrackByAnimationId",
      "AssetService.CreateEditable.*",
      "ContextActionService.GetButton",
      "HumanoidRigDescription.GetJoint.*",
      "MaterialService.GetMaterialVariant",
      "NetworkReplicator.GetPlayer",
      "BasePart.GetNetworkOwner",
      "Players.GetPlayerByUserId",
      "Players.GetPlayerFromCharacter",
      "RemoteCommandService.GetExecutingPlayer",
      "TeleportService.GetArrivingTeleportGui",
      "UserInputService.GetFocusedTextBox",
      "BranchService.FindInstanceByIdentity",
      "TextFilterTranslatedResult.GetTranslationForLocale",
      "TestFailure.GetSource",
    ].join("|") +
    ")$",
);

/** Results that are narrower than the dump says. */
const RESULTS = {
  "BasePart.GetNetworkOwner": "Player",
  "BasePart.SubtractAsync": "PartOperation",
  "BasePart.UnionAsync": "PartOperation",
  "BasePart.IntersectAsync": "PartOperation",
};

/** Properties whose instance is always there. */
const ALWAYS = new Set(["Workspace.Terrain", "Workspace.CurrentCamera", "TextChatMessage.TextChannel"]);

/** What an event passes, where the dump is vague: `Option` for what may be missing. */
const EVENTS = {
  "Instance.AncestryChanged": "Instance, Option<Instance>",
  "Humanoid.Seated": "bool, Option<BasePart>",
  // Left out: arguments that scripts hardly use, since a Rust closure has to name them all.
  "Player.Chatted": "String",
  "Players.PlayerRemoving": "Player",
  "GuiBase2d.SelectionChanged": "bool, Option<GuiObject>, Option<GuiObject>",
  "TextBox.FocusLost": "bool, Option<InputObject>",
  "ObjectValue.Changed": "Option<Instance>",
  "UIPageLayout.PageEnter": "GuiObject",
  "UIPageLayout.PageLeave": "GuiObject",
  "UIPageLayout.Stopped": "Option<GuiObject>",
  "ScriptContext.Error": "String, String, Option<Instance>",
  "TextChatCommand.Triggered": "TextSource, String",
};

/** Classes without members of their own that scripts use. */
const NAMED = `ReplicatedStorage ServerStorage ServerScriptService StarterPack StarterPlayerScripts
  StarterCharacterScripts`.split(/\s+/);

const DATA = new Map(
  `Vector3 Vector2 CFrame Color3 UDim2 UDim BrickColor NumberRange NumberSequence ColorSequence Font Rect Ray Region3
  RaycastParams OverlapParams RaycastResult TweenInfo PhysicalProperties DateTime Content Faces Axes Vector3int16
  Region3int16`
    .split(/\s+/)
    .map((n) => [n, n]),
);
DATA.set("ContentId", "String").set("CoordinateFrame", "CFrame").set("OptionalCoordinateFrame", "Option<CFrame>");
DATA.set("RBXScriptConnection", "Connection").set("Instances", "Vec<Instance>");
/** Passed by reference, as they aren't `Copy`. */
const OWNED = new Set(["RaycastParams", "OverlapParams"]);

const skipped = {};
const skip = (why) => {
  skipped[why] = (skipped[why] ?? 0) + 1;
  return null;
};

function snake(name) {
  const words = name
    .replace(/CFrame/g, "Cframe")
    .replace(/UDim/g, "Udim")
    .replace(/([a-z0-9])([A-Z])/g, "$1_$2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1_$2")
    .toLowerCase();
  return KEYWORDS.has(words) ? `${words}_` : words;
}

const enums = new Map(
  dump.Enums.map((e) => [e.Name, e.Items.filter((i) => i.Name !== "Self" && !(i.Tags ?? []).includes("Deprecated"))]),
);

const tags = (x) => new Set((x.Tags ?? []).filter((t) => typeof t === "string"));
const open = (x) => ["Deprecated", "Hidden", "NotScriptable"].every((t) => !tags(x).has(t));
const reads = (m) => (m.Security?.Read ?? m.Security ?? "None") === "None";
const writes = (m) => m.Security === "None" || m.Security?.Write === "None";

/** The Rust type for a value that Roblox gives. */
function given(type) {
  if (Array.isArray(type)) {
    const all = type.map(given);
    return all.includes(null) ? null : `(${all.join(", ")})`;
  }
  const maybe = type.Name.endsWith("?");
  const name = type.Name.replace(/\?$/, "");
  const inner = (() => {
    switch (type.Category) {
      case "Class":
        return classes.has(name) && !tags(classes.get(name)).has("Deprecated") ? name : skip(`class ${name}`);
      case "Enum":
        return enums.get(name)?.length > 0 ? `Enum::${name}` : skip(name);
      case "DataType":
        return DATA.get(name) ?? skip(name);
      case "Primitive":
        return { string: "String", bool: "bool", float: "f64", double: "f64", int: "i32", int64: "i64", null: "()" }[name];
      case "Group":
        return { Array: "Vec<Variant>", Dictionary: "Dictionary", Map: "Dictionary", Variant: "Variant" }[name] ?? skip(name);
    }
  })();
  return inner && maybe && inner !== "Variant" ? `Option<${inner}>` : inner;
}

/** The Rust type for a value that Roblox takes. */
function taken(type) {
  if (type.Name === "User") return "i64";
  const base = given(type);
  if (!base) return null;
  if (base === "String") return "&str";
  if (base === "Option<String>") return "Option<&str>";
  const list = base.match(/^Vec<(.*)>$/);
  if (list) return `&[${list[1]}]`;
  const byRef = type.Category === "Class" || OWNED.has(base) || base === "Variant" || base === "Dictionary";
  return byRef ? `&${base}` : base;
}

function method(cls, m) {
  const id = `${cls.Name}.${m.Name}`;
  let ret = TYPES[id] ?? given(m.ReturnType);
  if (!ret) return [];
  if (m.ReturnType.Name === "RBXScriptSignal") ret = "Signal<()>";
  if (m.ReturnType.Category === "Class") ret = RESULTS[id] ?? ret;
  if (MAY_MISS.test(id)) ret = `Option<${ret}>`;
  const several = ret.startsWith("(") && ret !== "()";
  const make = (params, name) => {
    // Any instance will do, such as the parent of a part that touched something.
    const types = params.map((p) => (id === "Players.GetPlayerFromCharacter" ? "&Instance" : taken(p.Type)));
    if (types.includes(null)) return null;
    const names = params.map((p) => {
      const n = snake(p.Name.replace(/[^A-Za-z0-9_]/g, "_"));
      return n === "self" ? "this" : n;
    });
    const seen = new Set();
    names.forEach((n, i) => {
      if (seen.has(n)) names[i] = `${n}${i + 1}`;
      seen.add(names[i]);
    });
    const list = names.map((n, i) => `, ${n}: ${types[i]}`).join("");
    const call = `$self:${m.Name}(${names.map((n) => `$${n}`).join(", ")})`;
    const body = several ? `{ ${call} }` : call;
    const arrow = ret === "()" ? "" : ` -> ${ret}`;
    const doc = tags(m).has("Yields") ? "    /// Waits.\n" : "";
    return `${doc}    pub fn ${name}(&self${list})${arrow} { luau!("${body}") }`;
  };
  const firstDefault = m.Parameters.findIndex((p) => "Default" in p);
  const name = snake(m.Name);
  if (firstDefault < 0) return [make(m.Parameters, name)].filter(Boolean);
  const out = [make(m.Parameters.slice(0, firstDefault), name), make(m.Parameters, `${name}_with`)];
  return out.filter(Boolean);
}

function property(cls, m) {
  const id = `${cls.Name}.${m.Name}`;
  const name = snake(m.Name);
  const isClass = m.ValueType.Category === "Class";
  let type = given(m.ValueType);
  const take = taken(m.ValueType);
  if (!type || !take) return [];
  if (isClass && !ALWAYS.has(id)) type = `Option<${type}>`;
  const out = [`    pub fn ${name}(&self) -> ${type} { luau!("$self.${m.Name}") }`];
  if (writes(m) && !tags(m).has("ReadOnly")) {
    out.push(`    pub fn set_${name}(&self, value: ${take}) { luau!("$self.${m.Name} = $value") }`);
    if (isClass) out.push(`    pub fn clear_${name}(&self) { luau!("$self.${m.Name} = nil") }`);
  }
  return out;
}

function event(cls, m) {
  const types = EVENTS[`${cls.Name}.${m.Name}`]?.split(/, (?![^<]*>)/) ?? m.Parameters.map((p) => given(p.Type));
  if (types.includes(null) || types.length > 7) return [];
  const args = types.length === 1 ? `(${types[0]},)` : `(${types.join(", ")})`;
  return [`    pub fn ${snake(m.Name)}(&self) -> Signal<${args}> { luau!("$self.${m.Name}") }`];
}

const members = new Map();
for (const cls of dump.Classes) {
  if (tags(cls).has("Deprecated")) continue;
  const lines = [];
  const names = new Set();
  for (const m of cls.Members) {
    if (!open(m) || !reads(m) || BY_HAND.has(`${cls.Name}.${m.Name}`)) continue;
    const made = { Property: property, Function: method, Event: event }[m.MemberType]?.(cls, m) ?? [];
    for (const line of made) {
      const name = line.match(/pub fn (\w+)/)[1];
      if (names.has(name)) {
        skip(`second ${cls.Name}.${name}`);
        continue;
      }
      names.add(name);
      lines.push(line);
    }
  }
  members.set(cls.Name, lines);
}

// A class that can't be made, does nothing and is nobody's parent is left out.
const keep = new Set();
const add = (name) => {
  while (name && classes.has(name) && !keep.has(name)) {
    keep.add(name);
    name = classes.get(name).Superclass;
  }
};
for (const id of BY_HAND) add(id.split(".")[0]);
NAMED.forEach(add);
for (const [name, lines] of members) {
  if (lines.length > 0 || !tags(classes.get(name)).has("NotCreatable")) add(name);
}
for (const lines of members.values()) {
  for (const word of lines.join(" ").match(/\b[A-Z]\w+/g) ?? []) if (members.has(word)) add(word);
}

const out = ["// Generated by tools/apigen.mjs from Roblox's API dump. Don't edit.", ""];
for (let n = 0; n <= 7; n++) {
  const types = [..."ABCDEFG"].slice(0, n);
  const args = n === 1 ? "(A,)" : `(${types.join(", ")})`;
  const got = n === 1 ? "A" : args;
  const call = n < 2 ? "$self:Wait()" : "{ $self:Wait() }";
  out.push(
    `impl${n ? `<${types.join(", ")}>` : ""} Signal<${args}> {`,
    `    pub fn connect<Handler: FnMut(${types.join(", ")}) + 'static>(&self, f: Handler) -> Connection { luau!("$self:Connect($f)") }`,
    `    /// Calls \`f\` the next time only.`,
    `    pub fn once<Handler: FnMut(${types.join(", ")}) + 'static>(&self, f: Handler) -> Connection { luau!("$self:Once($f)") }`,
    `    /// Waits for the event.`,
    `    pub fn wait(&self)${n ? ` -> ${got}` : ""} { luau!("${call}") }`,
    "}",
  );
}
for (const cls of dump.Classes) {
  if (!keep.has(cls.Name)) continue;
  const up = keep.has(cls.Superclass) ? `: ${cls.Superclass}` : "";
  out.push(`class!(${cls.Name}${up});`);
  const lines = [];
  const kinds = tags(cls);
  if (kinds.has("Service")) {
    lines.push(`    pub fn service() -> ${cls.Name} { luau!("@service ${cls.Name}") }`);
  } else if (!kinds.has("NotCreatable")) {
    lines.push(`    pub fn new() -> ${cls.Name} { luau!("Instance.new(\\"${cls.Name}\\")") }`);
  }
  const isInstance = (c) => c && (c.Name === "Instance" || isInstance(classes.get(c.Superclass)));
  if (!kinds.has("Service") && isInstance(cls)) {
    lines.push("    /// Copies the instance and everything inside it.");
    lines.push(`    pub fn clone(&self) -> ${cls.Name} { luau!("$self:Clone()") }`);
  }
  lines.push(...(members.get(cls.Name) ?? []));
  if (lines.length > 0) out.push(`impl ${cls.Name} {`, ...lines, "}");
}
out.push("", "/// Roblox's enums, as in `Enum::Material::Neon`.", "pub mod Enum {");
for (const [name, items] of enums) {
  if (items.length > 0) out.push(`    enumeration!(${name} { ${items.map((i) => i.Name).join(", ")} });`);
}
out.push("}", "");
process.stdout.write(out.join("\n"));
console.error(`${keep.size} classes, ${out.length} lines; left out: ${JSON.stringify(skipped)}`);
