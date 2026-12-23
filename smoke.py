import wasmtime as wt, wasmtime.component as w
import sys

engine = wt.Engine()
component = w.Component.from_file(engine, "dist/plugin.wasm")
link = w.Linker(engine)
link.add_wasip2()
store = wt.Store(engine)
store.set_wasi(wt.WasiConfig())


def record(**fields):
    rec = w.Record()
    for k, v in fields.items():
        setattr(rec, k, v)
    return rec


memory = {}
opens = []


def call(name, *args):
    if name == "invoking-project":
        return w.ResourceHost.own(1, 1)
    if name == "[method]project.root":
        args[0].drop(store)
        return "/"
    if name == "plugin-dir":
        return "/private"
    if name == "schedule":
        return None
    if name == "stat":
        return record(kind="file", size=123, modified=None)
    if name == "write-file":
        memory[args[0]] = args[1]
        return None
    if name == "read-file":
        return memory.get(args[0], "")
    if name == "open":
        opens.append(args[0])
        return None
    raise Exception(name)


with link.root() as root:
    for imp, t in component.type.imports(engine).items():
        if not imp.startswith("openidea:"):
            continue
        with root.add_instance(imp) as module:
            for n, typ in t.ty.exports(engine).items():
                if hasattr(typ, "ty"):
                    typ = typ.ty
                if isinstance(typ, w.ResourceType):
                    module.add_resource(
                        n,
                        w.ResourceType.host({"project": 1, "invocation": 2}.get(n, 3)),
                        lambda s, r: None,
                    )
                if isinstance(typ, w.FuncType):
                    module.add_func(n, lambda s, *args, name=n: call(name, *args))
instance = link.instantiate(store, component)


def run(interface, method, *args):
    key = instance.get_export_index(store, "openidea:plugin/" + interface + "@1.25.0")
    f = instance.get_func(store, instance.get_export_index(store, method, key))
    result = f(store, *args)
    f.post_return(store)
    return result


run(
    "lifecycle",
    "activate",
    record(
        **{
            "plugin-id": "hhwtbhacker.oi-tab",
            "plugin-version": "1.0.0",
            "api-version": "1.25",
            "capabilities": ["project.read", "events"],
        }
    ),
)


def handle(event):
    run("event-handler", "handle", [event], w.ResourceHost.borrow(1, 2))


handle(w.Variant("file-opened", "/main.cpp"))
key = next(iter(memory)).removesuffix(".root")
memory[key + ".request"] = "a" * 32 + "\n/home/中文 a.cpp"
for i in range(2):
    handle(w.Variant("other", record(kind="timer", data='"oi"')))
assert opens == ["/home/中文 a.cpp"] and memory[key + ".ack"] == "a" * 32 + "\nok"
print("Component dispatch OK")
