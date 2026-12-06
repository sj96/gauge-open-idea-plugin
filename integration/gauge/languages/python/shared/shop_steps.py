from getgauge.python import step


@step("Open the shop as <user>")
def open_shop(user):
    print("shop opened by " + user)


@step(["Close the shop", "Shut the shop"])
def close_shop():
    print("shop closed")
