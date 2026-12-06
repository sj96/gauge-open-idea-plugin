package stepImpl

import (
	"fmt"

	// The steps of a package of another module: importing it registers them.
	_ "example.com/shared/steplib"
	"github.com/getgauge-contrib/gauge-go/gauge"
)

var _ = gauge.Step("Buy <n> apples", func(n string) {
	fmt.Println("bought " + n + " apples")
})
