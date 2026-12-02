async def fetch_all(urls, limit=5):
    gate = asyncio.Semaphore(limit)

    async def fetch(client, url):
        async with gate:
            response = await client.get(url, timeout=10)
            return url, response.status_code

    async with httpx.AsyncClient() as client:
        tasks = [fetch(client, url) for url in urls]
        return dict(await asyncio.gather(*tasks))
