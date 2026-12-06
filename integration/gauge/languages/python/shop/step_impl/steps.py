from getgauge.python import step

# Gauge does not take the steps of a module that is only imported.
import helpers.only_imported  # noqa: F401


@step("Buy <n> apples")
def buy(n):
    print("bought " + n + " apples")
