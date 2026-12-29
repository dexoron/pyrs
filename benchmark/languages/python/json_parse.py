import json


def bench(n):
    data = "[" + "123,45,6," * n + "0]"
    values = json.loads(data)
    total = 0
    for i in range(len(values)):
        total += int(values[i])
    return total
