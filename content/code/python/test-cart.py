@pytest.mark.parametrize(
    ("prices", "discount", "total"),
    [
        ([], 0, 0),
        ([10, 20], 0, 30),
        ([10, 20], 0.5, 15),
    ],
)
def test_total(prices, discount, total):
    cart = Cart(discount=discount)
    for price in prices:
        cart.add(price)
    assert cart.total() == pytest.approx(total)
