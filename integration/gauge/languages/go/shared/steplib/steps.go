// Package steplib holds the steps several projects share.
package steplib

import (
	"fmt"

	"github.com/getgauge-contrib/gauge-go/gauge"
)

var _ = gauge.Step("Open the shop as <user>", func(user string) {
	fmt.Println("shop opened by " + user)
})

var _ = gauge.Step("Shut the shop", func() {
	fmt.Println("shop closed")
})
