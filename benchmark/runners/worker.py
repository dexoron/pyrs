"""One persistent worker per test, identical source for all Python implementations."""

import sys

kind, source, entry = sys.argv[1:]


def serve(call):
    print("READY", flush=True)
    for line in sys.stdin:
        print(call(int(line)), flush=True)


if kind == "monty":
    from pydantic_monty import Monty

    with Monty() as pool, pool.checkout() as session:
        with open(source) as file:
            session.feed_run(file.read())
        serve(lambda n: session.feed_run(entry + "(n)", inputs={"n": n}))
elif kind == "extension":
    sys.path.insert(0, source)
    import kernel

    assert not kernel.__file__.endswith(".py")
    serve(getattr(kernel, entry))
else:
    namespace = {"__name__": "kernel"}
    with open(source) as file:
        exec(compile(file.read(), source, "exec"), namespace)  # noqa: S102 - trusted suite files
    serve(namespace[entry])
