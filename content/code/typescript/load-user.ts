export async function loadUser(id: number): Promise<User | null> {
  const response = await fetch(`/api/users/${id}`, {
    headers: { Accept: "application/json" },
  });
  if (response.status === 404) {
    return null;
  }
  if (!response.ok) {
    throw new Error(`The server said ${response.status}`);
  }
  return (await response.json()) as User;
}
