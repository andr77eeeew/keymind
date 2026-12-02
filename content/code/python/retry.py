def retry(action, attempts=3, delay=0.5):
    for attempt in range(1, attempts + 1):
        try:
            return action()
        except OSError as error:
            if attempt == attempts:
                raise
            print(f"Attempt {attempt} failed: {error}")
            time.sleep(delay * 2**attempt)
