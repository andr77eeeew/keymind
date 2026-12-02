class Inventory:
    def __init__(self):
        self._stock = {}

    def add(self, name, count=1):
        self._stock[name] = self._stock.get(name, 0) + count

    def take(self, name, count=1):
        left = self._stock.get(name, 0) - count
        if left < 0:
            raise KeyError(f"not enough {name!r}")
        self._stock[name] = left
