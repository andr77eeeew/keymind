type Point struct {
	X, Y float64
}

func (p Point) Distance(q Point) float64 {
	return math.Hypot(q.X-p.X, q.Y-p.Y)
}

func (p *Point) Move(dx, dy float64) {
	p.X += dx
	p.Y += dy
}
