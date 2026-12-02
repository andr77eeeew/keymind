@dataclass(frozen=True)
class Price:
    amount: int
    currency: str = "EUR"

    def __add__(self, other: "Price") -> "Price":
        if self.currency != other.currency:
            raise ValueError("currencies do not match")
        return Price(self.amount + other.amount, self.currency)

    def __str__(self) -> str:
        return f"{self.amount / 100:.2f} {self.currency}"
