def multiply(a, b):
    if len(a[0]) != len(b):
        raise ValueError("the shapes do not match")
    columns = list(zip(*b))
    return [
        [sum(x * y for x, y in zip(row, column)) for column in columns]
        for row in a
    ]
