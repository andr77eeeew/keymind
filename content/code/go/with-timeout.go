ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
defer cancel()

select {
case result := <-search(ctx, "golang"):
	fmt.Printf("found %d items\n", len(result))
case <-ctx.Done():
	fmt.Println("gave up:", ctx.Err())
}
